#!/usr/bin/env bash
# Gives GitHub what it needs to sign OddSnap for Mac in a release. Run it once on your Mac, and again when the
# certificate or the password changes. The certificate and what you type go to the repository's secrets, where nobody
# can read them again, and nowhere else.
#
#   scripts/desktop/setup-signing.sh              takes the "Developer ID Application" certificate from your keychain
#   scripts/desktop/setup-signing.sh <.p12 file>  takes it from a file exported in Keychain Access
#
# It can also be opened with a double click when its name ends in .command. It asks for three things:
#   1. Your GitHub account, in the browser.
#   2. The password of this Mac, in a window of macOS. The certificate can't leave the keychain without it.
#   3. An app-specific password: account.apple.com > Sign-In and Security > App-Specific Passwords.
set -euo pipefail

repository=jasperdevs/odd-snap
PATH=$PATH:/opt/homebrew/bin:/usr/local/bin
stop() { echo; echo "$1" >&2; echo "Nothing was saved." >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

echo "1 of 3: GitHub"
command -v gh > /dev/null || stop "This needs GitHub's program: brew install gh"
allowed() { [ "$(gh api "repos/$repository" --jq .permissions.push 2> /dev/null)" = true ]; }
if ! allowed; then
    # Only for this, so that the account you use on this Mac stays as it is.
    export GH_CONFIG_DIR=$work/gh
    echo "Log in with an account that can change $repository."
    gh auth login --hostname github.com --git-protocol ssh --skip-ssh-key --web --insecure-storage || stop "The login to GitHub didn't work."
    allowed || stop "This account can't change $repository."
fi

echo
echo "2 of 3: the certificate"
certificate=${1:-$work/certificate.p12}
if [ $# -gt 0 ]; then
    read -rsp "Password of the .p12 file: " certificate_password; echo
else
    echo "macOS now asks for the password of this Mac. Type it and choose Allow."
    certificate_password=$(uuidgen)
    cat > "$work/take.swift" <<'SWIFT'
import Foundation
import Security

// Writes the newest "Developer ID Application" certificate and its key to a file, and leaves all the others alone.
func fail(_ text: String) -> Never {
    FileHandle.standardError.write(Data((text + "\n").utf8))
    exit(1)
}

func explain(_ status: OSStatus) -> String { SecCopyErrorMessageString(status, nil) as String? ?? "error \(status)" }

func end(_ certificate: SecCertificate) -> Double {
    let values = SecCertificateCopyValues(certificate, [kSecOIDX509V1ValidityNotAfter] as CFArray, nil) as? [CFString: [CFString: Any]]
    return (values?[kSecOIDX509V1ValidityNotAfter]?[kSecPropertyKeyValue] as? NSNumber)?.doubleValue ?? 0
}

let query: [CFString: Any] = [kSecClass: kSecClassIdentity, kSecMatchLimit: kSecMatchLimitAll, kSecReturnRef: true]

var found: CFTypeRef?
let search = SecItemCopyMatching(query as CFDictionary, &found)
guard search == errSecSuccess || search == errSecItemNotFound else { fail(explain(search)) }
var newest: (identity: SecIdentity, end: Double)?
for identity in found as? [SecIdentity] ?? [] {
    var certificate: SecCertificate?
    SecIdentityCopyCertificate(identity, &certificate)
    guard let certificate, let name = SecCertificateCopySubjectSummary(certificate) as String?, name.hasPrefix("Developer ID Application:") else { continue }
    let until = end(certificate)
    if until > Date().timeIntervalSinceReferenceDate, until > newest?.end ?? 0 { newest = (identity, until) }
}
guard let newest else { fail("There is no valid \"Developer ID Application\" certificate in the keychain.") }

let password = (ProcessInfo.processInfo.environment["P12"] ?? "") as CFString
var options = SecItemImportExportKeyParameters()
options.version = UInt32(SEC_KEY_IMPORT_EXPORT_PARAMS_VERSION)
options.passphrase = Unmanaged.passUnretained(password)
var data: CFData?
let result = SecItemExport(newest.identity, .formatPKCS12, [], &options, &data)
guard result == errSecSuccess, let data else { fail(explain(result)) }
guard FileManager.default.createFile(atPath: CommandLine.arguments[1], contents: data as Data, attributes: [.posixPermissions: 0o600]) else { fail("The certificate can't be written.") }
SWIFT
    # macOS shows this name when it asks.
    xcrun swiftc -suppress-warnings -o "$work/OddSnap signing" "$work/take.swift" || stop "This needs Xcode, or: xcode-select --install"
    P12=$certificate_password "$work/OddSnap signing" "$certificate" || stop "The certificate stayed in the keychain."
fi

# macOS makes .p12 files in an older format, which newer versions of openssl only read with -legacy.
read_certificate() { P12=$certificate_password openssl pkcs12 -in "$certificate" -passin env:P12 -clcerts -nokeys "$@" 2> /dev/null; }
subject=$( (read_certificate || read_certificate -legacy) | openssl x509 -noout -subject 2> /dev/null) || stop "The password is wrong, or this is not a .p12 file."
case $subject in *"Developer ID Application"*) ;; *) stop "This is another certificate: $subject" ;; esac
team=$(printf %s "$subject" | sed -E 's/.*OU ?= ?([A-Z0-9]{10}).*/\1/')
echo "Found it, for the team $team."

echo
echo "3 of 3: Apple"
echo "Your browser opens your Apple account. There: Sign-In and Security > App-Specific Passwords > +, with any name."
open https://account.apple.com/account/manage || true
while true; do
    read -rp "Email of your Apple account: " apple_id
    read -rsp "The app-specific password (it looks like abcd-efgh-ijkl-mnop): " notary_password; echo
    echo "Asking Apple whether that works..."
    xcrun notarytool history --apple-id "$apple_id" --team-id "$team" --password "$notary_password" > /dev/null && break
    echo "Apple didn't accept that. Try again, or close this window to stop."
done

save() { gh secret set "$1" --repo "$repository"; }
base64 < "$certificate" | tr -d '\n' | save MAC_CERTIFICATE
printf %s "$certificate_password" | save MAC_CERTIFICATE_PASSWORD
printf %s "$apple_id" | save MAC_NOTARY_APPLE_ID
printf %s "$team" | save MAC_NOTARY_TEAM_ID
printf %s "$notary_password" | save MAC_NOTARY_PASSWORD
echo
echo "Done. OddSnap for Mac is signed from the next release on. You can close this window."
[ $# -eq 0 ] || echo "You can delete $certificate now."
