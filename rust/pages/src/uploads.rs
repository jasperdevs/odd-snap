//! The Uploads page. Every service has its own part, which is only there while that service is chosen.

use crate::content::{button, choice, control, group, info, not};
use crate::{Control, Group, Kind, Row, Rule, Setting};

pub const HIDDEN: &str = "Hidden for safety. Paste a new value to replace it.";
pub const SERVICE: &str = "ImageUploadDestination";
pub const LENS_SERVICE: &str = "ImageUploadSettings.AiChatUploadDestination";
pub const TOOL: &str = "ImageUploadSettings.AiChatProvider";
const SYNCED: &str = "ImageUploadSettings.AiChatUploadDestinationSynced";
const FOLD: &str = "Capture straight into an AI tool with a shortcut";
const PICTURES: &[&str] = &["PNG", "JPG", "GIF"];

/// The page is found by them, also while another one is chosen.
pub const SERVICES: &[&str] = &[
    "Litterbox (temp)",
    "tmpfiles.org (temp)",
    "Uguu (temp)",
    "Gofile (free)",
    "Catbox (free)",
    "file.io (temp)",
    "Imgur",
    "ImgBB (API key)",
    "imgpile (API token)",
    "Gyazo (API token)",
    "Dropbox",
    "Google Drive",
    "OneDrive",
    "Azure Blob",
    "GitHub",
    "Immich",
    "FTP",
    "SFTP",
    "WebDAV",
    "S3 / R2 / B2",
    "Custom HTTP",
];

const NUMBERS: [i64; 21] = [4, 22, 7, 23, 3, 6, 1, 2, 24, 5, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19];

fn service(
    title: &'static str,
    number: &'static [i64],
    badges: &'static [&'static str],
    description: &'static str,
    rows: Vec<Row>,
) -> Group {
    Group { badges, description, ..group(title, rows) }.shown(Rule::Is(SERVICE, number))
}

fn field(title: &'static str, name: &'static str, hint: &'static str, control: Control) -> Row {
    info(None, title, "").with(control.name(name).hint(hint))
}

fn text(title: &'static str, key: &'static str, name: &'static str, hint: &'static str) -> Row {
    let kind = Kind::Text { placeholder: "", lines: false, code: true, tags: &[] };
    field(title, name, hint, control(kind, Setting::Key(key)))
}

fn secret(title: &'static str, key: &'static str, name: &'static str) -> Row {
    field(title, name, HIDDEN, control(Kind::Secret, Setting::Key(key)))
}

fn note(text: &'static str) -> Vec<Row> {
    vec![info(None, text, "")]
}

fn row(icon: char, title: &'static str, description: &'static str, control: Control) -> Row {
    info(Some(icon), title, description).with(control)
}

fn switch(key: &'static str) -> Control {
    control(Kind::Switch, Setting::Key(key))
}

pub fn groups() -> Vec<Group> {
    let mut hosts = vec![("Recommended: free, no setup", 21)];
    hosts.extend(SERVICES.iter().copied().zip(NUMBERS));
    let all: Vec<_> = [("None", 0)].into_iter().chain(hosts.iter().copied()).collect();
    let mut groups = vec![group(
        "Destination",
        vec![row('\u{e898}', "Upload service", "Choose where screenshots and captures are uploaded.", choice(SERVICE, &all))],
    )];
    groups.extend(services());
    groups.extend([
        group(
            "Auto-upload",
            vec![
                row(
                    '\u{e722}',
                    "Auto-upload screenshots",
                    "Upload images immediately after capture.",
                    switch("AutoUploadScreenshots").hint("Uploads screenshots after capture"),
                ),
                row(
                    '\u{e714}',
                    "Auto-upload GIFs",
                    "Upload animated GIF captures after recording.",
                    switch("AutoUploadGifs").hint("Uploads GIF captures after recording"),
                ),
                row(
                    '\u{e714}',
                    "Auto-upload videos",
                    "Upload video captures when recording completes.",
                    switch("AutoUploadVideos").hint("Uploads video captures when recording completes"),
                ),
            ],
        ),
        group(
            "Test",
            vec![row(
                '\u{e9d5}',
                "Test upload",
                "Send a tiny image to check that uploads work.",
                button("Test upload", "test-upload").later(&["Uploading..."]).hint("Sends a tiny 1x1 pixel image to test your configuration"),
            )],
        )
        .shown(Rule::All(vec![
            not(Rule::Is(SERVICE, &[0])),
            not(Rule::All(vec![Rule::Is(SERVICE, &[20]), Rule::Is(TOOL, &[-1])])),
        ])),
    ]);
    groups.extend(ai_tools(&hosts).into_iter().map(|g| Group { fold: Some(FOLD), ..g }));
    groups
}

fn ai_tools(hosts: &[(&str, i64)]) -> [Group; 4] {
    const LENS: &[i64] = &[4];
    let tool = row(
        '\u{e950}',
        "AI tool",
        "Choose the app OddSnap opens after an AI redirect capture.",
        choice(TOOL, &[("None", -1), ("ChatGPT", 0), ("Claude", 1), ("Gemini", 3), ("Google Lens", 4)]),
    );
    let mut first = group("AI tools", vec![tool]);
    first.description =
        "You don't need this to open a capture in ChatGPT, Claude, Gemini or Google Lens. Use Open in, in the capture's menu.";
    [
        first,
        group(
            "Hotkey",
            vec![row(
                '\u{e765}',
                "AI Redirect hotkey",
                "Capture and send a region to the selected AI tool.",
                control(Kind::Shortcut, Setting::Shortcut(crate::AI_REDIRECT)).hint("Press a key combination for AI Redirect"),
            )],
        ),
        group(
            "Test",
            vec![row(
                '\u{e8a7}',
                "Test AI redirect",
                "Verify the selected AI tool opens with the current redirect setup.",
                button("Test redirect", "test-ai-redirect")
                    .later(&["Testing..."])
                    .hint("Opens the selected AI tool; Google Lens also tests the hosted image upload"),
            )],
        )
        .shown(not(Rule::Is(TOOL, &[-1]))),
        group(
            "Hosted image",
            vec![
                row(
                    '\u{e8ab}',
                    "Synced with Images uploads",
                    "Use the same image host for Google Lens redirects.",
                    switch(SYNCED),
                ),
                row(
                    '\u{e898}',
                    "Lens upload service",
                    "Pick the public host used before opening Google Lens.",
                    choice(LENS_SERVICE, hosts).enabled(not(Rule::On(SYNCED))),
                ),
                info(None, "", "Google Lens needs a public image URL, so OddSnap uploads first and then opens Lens."),
            ],
        )
        .shown(Rule::Is(TOOL, LENS)),
    ]
}

fn services() -> Vec<Group> {
    const ANY: &str = "Any file";
    const PUBLIC: &str = "Public URL base (optional)";
    let headers = Kind::Text { placeholder: "", lines: true, code: true, tags: &[] };
    let port = control(Kind::Number { min: 1, max: 65_535 }, Setting::Key("ImageUploadSettings.SftpPort"));
    vec![
        service(
            "Imgur",
            &[1],
            PICTURES,
            "20MB images · 200MB GIF · Free",
            vec![
                text(
                    "Client ID",
                    "ImageUploadSettings.ImgurClientId",
                    "Imgur client ID",
                    "Optional. Leave it empty to upload without an account.",
                ),
                field(
                    "Access token",
                    "Imgur access token",
                    "Optional. Uploads go to your Imgur account.",
                    control(Kind::Secret, Setting::Key("ImageUploadSettings.ImgurAccessToken")),
                ),
            ],
        ),
        service(
            "ImgBB",
            &[2],
            PICTURES,
            "32MB max · Free",
            vec![field(
                "API key",
                "ImgBB API key",
                "Get a free API key at api.imgbb.com",
                control(Kind::Secret, Setting::Key("ImageUploadSettings.ImgBBApiKey")),
            )],
        ),
        service(
            "imgpile",
            &[24],
            &["Image", "API token"],
            "100MB max · Direct CDN URL",
            vec![secret("API token", "ImageUploadSettings.ImgPileApiToken", "imgpile API token")],
        ),
        service("Catbox", &[3], &[ANY], "200MB max · Free · Permanent", note("No setup required.")),
        service("Litterbox", &[4], &[ANY, "Expires 72h"], "200MB max · Free", note("Temporary host. No setup required.")),
        service(
            "Gyazo",
            &[5],
            PICTURES,
            "25MB max · Free tier + Pro $4/mo",
            vec![secret("Access token", "ImageUploadSettings.GyazoAccessToken", "Gyazo access token")],
        ),
        service(
            "file.io",
            &[6],
            &[ANY, "1 download then deleted"],
            "100MB max · Free",
            note("No setup required. Files delete after the first download."),
        ),
        service("Uguu", &[7], &[ANY, "Expires 48h"], "128MB max · Free", note("Temporary host. No setup required.")),
        service(
            "tmpfiles.org",
            &[22],
            &[ANY, "Temporary"],
            "100MB max · No setup",
            note("No setup required. Used by the automatic free-host filter when it fits the file."),
        ),
        service(
            "Gofile",
            &[23],
            &[ANY, "No setup"],
            "Free public share page",
            note("No setup required. Used after direct temporary hosts in the automatic filter."),
        ),
        service(
            "S3 / R2 / B2",
            &[18],
            &[ANY],
            "AWS S3, Cloudflare R2, Backblaze B2, MinIO, and similar services",
            vec![
                text(
                    "Endpoint URL",
                    "ImageUploadSettings.S3Endpoint",
                    "S3 endpoint URL",
                    "e.g. https://s3.us-east-1.amazonaws.com or https://your-id.r2.cloudflarestorage.com",
                ),
                text("Bucket", "ImageUploadSettings.S3Bucket", "S3 bucket", "Bucket name for S3-compatible uploads"),
                text("Region", "ImageUploadSettings.S3Region", "S3 region", "Region for S3-compatible uploads, or auto"),
                text(
                    "Access Key",
                    "ImageUploadSettings.S3AccessKey",
                    "S3 access key",
                    "Access key ID for the selected S3-compatible service",
                ),
                secret("Secret Key", "ImageUploadSettings.S3SecretKey", "S3 secret key"),
                text(
                    "Public URL (optional)",
                    "ImageUploadSettings.S3PublicUrl",
                    "S3 public URL",
                    "Custom domain for public links, e.g. https://cdn.example.com",
                ),
            ],
        ),
        service(
            "Dropbox",
            &[9],
            &[],
            "",
            vec![
                secret("Access token", "ImageUploadSettings.DropboxAccessToken", "Dropbox access token"),
                text(
                    "Folder / path prefix",
                    "ImageUploadSettings.DropboxPathPrefix",
                    "Dropbox path prefix",
                    "Dropbox folder or path prefix for uploads",
                ),
            ],
        ),
        service(
            "Google Drive",
            &[10],
            &[],
            "",
            vec![
                secret("Access token", "ImageUploadSettings.GoogleDriveAccessToken", "Google Drive access token"),
                text(
                    "Folder ID (optional)",
                    "ImageUploadSettings.GoogleDriveFolderId",
                    "Google Drive folder ID",
                    "Optional Google Drive folder ID for uploads",
                ),
            ],
        ),
        service(
            "OneDrive",
            &[11],
            &[],
            "",
            vec![
                secret("Access token", "ImageUploadSettings.OneDriveAccessToken", "OneDrive access token"),
                text("Folder", "ImageUploadSettings.OneDriveFolder", "OneDrive folder", "OneDrive folder for uploads"),
            ],
        ),
        service(
            "Azure Blob",
            &[12],
            &[],
            "",
            vec![secret("Container SAS URL", "ImageUploadSettings.AzureBlobSasUrl", "Azure Blob SAS URL")],
        ),
        service(
            "GitHub",
            &[13],
            &[],
            "",
            vec![
                secret("Token", "ImageUploadSettings.GitHubToken", "GitHub token"),
                text(
                    "Repo (owner/name)",
                    "ImageUploadSettings.GitHubRepo",
                    "GitHub repository",
                    "GitHub repository in owner/name format",
                ),
                text("Branch", "ImageUploadSettings.GitHubBranch", "GitHub branch", "GitHub branch used for uploads"),
            ],
        ),
        service(
            "Immich",
            &[14],
            &[],
            "",
            vec![
                text("Base URL", "ImageUploadSettings.ImmichBaseUrl", "Immich base URL", "Immich server base URL"),
                secret("API key", "ImageUploadSettings.ImmichApiKey", "Immich API key"),
            ],
        ),
        service(
            "FTP",
            &[15],
            &[],
            "",
            vec![
                text("FTP URL", "ImageUploadSettings.FtpUrl", "FTP URL", "FTP upload URL"),
                text("Username", "ImageUploadSettings.FtpUsername", "FTP username", "Username for FTP uploads"),
                secret("Password", "ImageUploadSettings.FtpPassword", "FTP password"),
                text(PUBLIC, "ImageUploadSettings.FtpPublicUrl", "FTP public URL base", "Public base URL for FTP uploads"),
            ],
        ),
        service(
            "SFTP",
            &[16],
            &[],
            "",
            vec![
                text("Host", "ImageUploadSettings.SftpHost", "SFTP host", "SFTP host name or IP address"),
                field("Port", "SFTP port", "SFTP port number", port),
                text("Username", "ImageUploadSettings.SftpUsername", "SFTP username", "Username for SFTP uploads"),
                secret("Password", "ImageUploadSettings.SftpPassword", "SFTP password"),
                text(
                    "Remote path",
                    "ImageUploadSettings.SftpRemotePath",
                    "SFTP remote path",
                    "Remote folder path for SFTP uploads",
                ),
                text(PUBLIC, "ImageUploadSettings.SftpPublicUrl", "SFTP public URL base", "Public base URL for SFTP uploads"),
                text(
                    "Server fingerprint (SHA256 hex)",
                    "ImageUploadSettings.SftpHostKeyFingerprint",
                    "SFTP host key fingerprint",
                    "Expected SFTP server SHA256 fingerprint",
                ),
            ],
        ),
        service(
            "WebDAV",
            &[17],
            &[],
            "",
            vec![
                text("WebDAV URL", "ImageUploadSettings.WebDavUrl", "WebDAV URL", "WebDAV upload URL"),
                text("Username", "ImageUploadSettings.WebDavUsername", "WebDAV username", "Username for WebDAV uploads"),
                secret("Password", "ImageUploadSettings.WebDavPassword", "WebDAV password"),
                text(
                    PUBLIC,
                    "ImageUploadSettings.WebDavPublicUrl",
                    "WebDAV public URL base",
                    "Public base URL for WebDAV uploads",
                ),
            ],
        ),
        service(
            "Custom HTTP",
            &[19],
            &[],
            "",
            vec![
                text(
                    "Upload URL",
                    "ImageUploadSettings.CustomUploadUrl",
                    "Custom upload URL",
                    "Custom HTTP endpoint for uploads",
                ),
                text(
                    "File form field name",
                    "ImageUploadSettings.CustomFileFormName",
                    "Custom file form field",
                    "Multipart form field name for the uploaded file",
                ),
                text(
                    "Response JSON path to URL",
                    "ImageUploadSettings.CustomResponseUrlPath",
                    "Custom response URL JSON path",
                    "Dot-separated path, e.g. data.url or just url",
                ),
                field(
                    "Custom headers",
                    "Custom upload headers",
                    "One per line, format: Name: Value",
                    control(headers, Setting::Key("ImageUploadSettings.CustomHeaders")),
                ),
            ],
        ),
    ]
}
