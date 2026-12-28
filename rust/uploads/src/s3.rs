//! Amazon S3 and the many that copy it: Cloudflare R2, Backblaze B2, MinIO and so on.

use crate::cloud::content_type;
use crate::request::{hex, random, Failure, Outcome, Request};
use crate::text::{blank, or, start, status_name};
use crate::time::utc;
use crate::uploader::Job;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use url::Url;

pub fn upload(job: &Job) -> Result<Outcome, Failure> {
    let s = job.settings;
    let kind = content_type(&job.name);
    let now = utc(job.now);
    let ending = job.name.rsplit_once('.').map_or(String::new(), |(_, ending)| format!(".{}", ending.to_lowercase()));
    let folder = if blank(&s.s3_path_prefix) { String::new() } else { format!("{}/", s.s3_path_prefix.trim_end_matches('/')) };
    let key = format!("{folder}oddsnap/{}_{}_{}{ending}", now.date, now.time, random());

    let endpoint = s.s3_endpoint.trim_end_matches('/');
    let endpoint = if endpoint.contains("://") { endpoint.to_owned() } else { format!("https://{endpoint}") };
    let object = format!("/{}/{key}", s.s3_bucket);
    let url = parse(&format!("{endpoint}{object}"))?;
    let host = url.host_str().unwrap_or_default();
    let signed_host = url.port().map_or(host.to_owned(), |port| format!("{host}:{port}"));
    // Signed the way that it is sent, so a space in a folder doesn't break it. A path in the endpoint is not part of it.
    let path = escaped(&object)?;

    let hash = hash_of(job.file).map_err(Failure::File)?;
    let time = format!("{}T{}Z", now.date, now.time);
    let headers = [("content-type", kind), ("host", &signed_host), ("x-amz-content-sha256", &hash), ("x-amz-date", &time)];
    let signer = Signer { access_key: &s.s3_access_key, secret_key: &s.s3_secret_key, region: or(&s.s3_region, "auto"), service: "s3" };
    let authorization = signer.authorization("PUT", &path, "", &headers, &hash);
    let mut request = Request::new("PUT", url.as_str())
        .file(job.file, kind)
        .header("x-amz-date", &time)
        .header("x-amz-content-sha256", &hash)
        .header("Authorization", authorization);
    // Amazon answers early. Some that copy it don't (R2), or refuse the signature then (Linode).
    request.ask_first = is_amazon(host);

    Ok(match job.refused(&request)? {
        None if blank(&s.s3_public_url) => Outcome::link(url),
        None => Outcome::link(format!("{}{}", s.s3_public_url.trim_end_matches('/'), escaped(&format!("/{key}"))?)),
        Some(answer) => Outcome::error(format!("S3 error ({}): {}", status_name(answer.status), start(&answer.text, 200))),
    })
}

fn parse(url: &str) -> Result<Url, Failure> {
    Url::parse(url).map_err(|_| Failure::Other("S3 uploads require an HTTPS endpoint.".to_owned()))
}

/// Only what can't be in an address. A folder that someone wrote with %20 stays that way.
fn escaped(path: &str) -> Result<String, Failure> {
    parse(&format!("https://x{path}")).map(|url| url.path().to_owned())
}

fn is_amazon(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host.ends_with(".amazonaws.com") || host.ends_with(".amazonaws.com.cn")
}

fn hash_of(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut piece = vec![0; 256 * 1024];
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(hex(&hash.finalize())),
            read => hash.update(&piece[..read]),
        }
    }
}

/// AWS Signature Version 4.
struct Signer<'a> {
    access_key: &'a str,
    secret_key: &'a str,
    region: &'a str,
    service: &'a str,
}

impl Signer<'_> {
    /// The headers have small names and are sorted by them. One of them is `x-amz-date`.
    fn authorization(&self, method: &str, path: &str, query: &str, headers: &[(&str, &str)], payload_hash: &str) -> String {
        let time = headers.iter().find(|(name, _)| *name == "x-amz-date").map_or("", |(_, value)| value);
        let day = time.split('T').next().unwrap_or_default();
        let lines: String = headers.iter().map(|(name, value)| format!("{name}:{value}\n")).collect();
        let names = headers.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(";");
        let request = format!("{method}\n{path}\n{query}\n{lines}\n{names}\n{payload_hash}");
        let scope = format!("{day}/{}/{}/aws4_request", self.region, self.service);
        let text = format!("AWS4-HMAC-SHA256\n{time}\n{scope}\n{}", hex(&Sha256::digest(request)));
        let signature = hex(&hmac(&self.key(day), &text));
        format!("AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={names}, Signature={signature}", self.access_key)
    }

    fn key(&self, day: &str) -> Vec<u8> {
        let first = format!("AWS4{}", self.secret_key).into_bytes();
        [day, self.region, self.service, "aws4_request"].iter().fold(first, |key, text| hmac(&key, text))
    }
}

fn hmac(key: &[u8], text: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("a key of any length fits");
    mac.update(text.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::upload;
    use crate::{Destination as To, Settings};

    const EXAMPLE: Signer = Signer {
        access_key: "AKIAIOSFODNN7EXAMPLE",
        secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        region: "us-east-1",
        service: "s3",
    };

    /// From "Signature Calculations for the Authorization Header" in the documentation of S3.
    #[test]
    fn signs_like_the_examples_of_amazon() {
        let host = ("host", "examplebucket.s3.amazonaws.com");
        let time = ("x-amz-date", "20130524T000000Z");
        let empty = hex(&Sha256::digest(""));
        let get = EXAMPLE.authorization("GET", "/test.txt", "", &[host, ("range", "bytes=0-9"), ("x-amz-content-sha256", &empty), time], &empty);
        assert_eq!(
            get,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );

        let hash = hex(&Sha256::digest("Welcome to Amazon S3."));
        assert_eq!(hash, "44ce7dd67c959e0d3524ffac1771dfbba87d2b6b4b4e99e42034a8b803f8b072");
        let headers = [
            ("date", "Fri, 24 May 2013 00:00:00 GMT"),
            host,
            ("x-amz-content-sha256", &hash),
            time,
            ("x-amz-storage-class", "REDUCED_REDUNDANCY"),
        ];
        let put = EXAMPLE.authorization("PUT", "/test%24file.text", "", &headers, &hash);
        assert!(put.ends_with("Signature=98ad721746da40c64f1a55b78f14c238d841ea1380cd77a1b5971af0ece108bd"), "{put}");

        let headers = [host, ("x-amz-content-sha256", empty.as_str()), time];
        let list = EXAMPLE.authorization("GET", "/", "max-keys=2&prefix=J", &headers, &empty);
        assert!(list.ends_with("Signature=34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"), "{list}");
    }

    fn settings(endpoint: &str) -> Settings {
        Settings {
            s3_endpoint: endpoint.into(),
            s3_bucket: "shots".into(),
            s3_access_key: "key".into(),
            s3_secret_key: "secret".into(),
            ..Settings::default()
        }
    }

    #[test]
    fn sends_a_signed_file() {
        let (outcome, asked) = upload(To::S3Compatible, &settings("https://s3.eu-west-1.amazonaws.com:443/"), [(200, "")]);
        assert!(asked[0].ask_first);
        assert!(asked[0].url.starts_with("https://s3.eu-west-1.amazonaws.com/shots/oddsnap/20") && asked[0].url.ends_with(".png"));
        assert_eq!(outcome.url, asked[0].url);
        assert_eq!(asked[0].header("x-amz-content-sha256"), Some(hex(&Sha256::digest("picture")).as_str()));
        let authorization = asked[0].header("Authorization").unwrap();
        assert!(authorization.contains("/auto/s3/aws4_request, SignedHeaders=content-type;host;x-amz-content-sha256;x-amz-date, "));

        // The same signature, made again from what was sent.
        let sent = Url::parse(&asked[0].url).unwrap();
        let hash = asked[0].header("x-amz-content-sha256").unwrap();
        let headers = [("content-type", "image/png"), ("host", sent.host_str().unwrap()), ("x-amz-content-sha256", hash), ("x-amz-date", asked[0].header("x-amz-date").unwrap())];
        let signer = Signer { access_key: "key", secret_key: "secret", region: "auto", service: "s3" };
        assert_eq!(signer.authorization("PUT", sent.path(), "", &headers, hash), authorization);
    }

    #[test]
    fn copies_of_s3_and_public_addresses() {
        let settings = Settings { s3_path_prefix: "my shots/".into(), s3_public_url: "https://cdn.example/".into(), ..settings("minio.local:9000") };
        let (outcome, asked) = upload(To::S3Compatible, &settings, [(200, "")]);
        assert!(!asked[0].ask_first);
        assert!(asked[0].url.starts_with("https://minio.local:9000/shots/my%20shots/oddsnap/"));
        assert!(outcome.url.starts_with("https://cdn.example/my%20shots/oddsnap/"));
        let (outcome, _) = upload(To::S3Compatible, &settings, [(403, "<Error>SignatureDoesNotMatch</Error>")]);
        assert_eq!(outcome.error, "S3 error (Forbidden): <Error>SignatureDoesNotMatch</Error>");
    }

    #[test]
    fn only_amazon_itself_is_asked_first() {
        for (host, expected) in [
            ("s3.eu-west-1.amazonaws.com", true),
            ("s3.cn-north-1.amazonaws.com.cn", true),
            ("account.r2.cloudflarestorage.com", false),
            ("amazonaws.com.example.net", false),
        ] {
            assert_eq!(is_amazon(host), expected);
        }
    }
}
