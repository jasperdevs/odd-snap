#!/usr/bin/env bash
# Gives GitHub what it needs to sign OddSnap for Mac in a release. Run it once on your Mac, and again when the
# certificate or the password changes. What you type goes to the repository's secrets and nowhere else.
#
# Have these two ready:
#   1. The certificate: Keychain Access > My Certificates > right-click "Developer ID Application" > Export, as a .p12
#      with a password you choose.
#   2. An app-specific password: account.apple.com > Sign-In and Security > App-Specific Passwords.
#
#   scripts/desktop/setup-signing.sh <the .p12 file>
set -euo pipefail

repository=jasperdevs/odd-snap
file=${1:?which .p12 file}
command -v gh > /dev/null || { echo "This needs GitHub's program: brew install gh" >&2; exit 1; }
gh auth status > /dev/null 2>&1 || gh auth login --hostname github.com --git-protocol https --web

read -rsp "Password of the .p12 file: " certificate_password; echo
# macOS makes .p12 files in an older format, which newer versions of openssl only read with -legacy.
read_certificate() { P12=$certificate_password openssl pkcs12 -in "$file" -passin env:P12 -clcerts -nokeys "$@" 2> /dev/null; }
subject=$( (read_certificate || read_certificate -legacy) | openssl x509 -noout -subject) || { echo "The password is wrong, or this is not a .p12 file." >&2; exit 1; }
case $subject in *"Developer ID Application"*) ;; *) echo "This is another certificate: $subject" >&2; exit 1 ;; esac
team=$(printf %s "$subject" | sed -E 's/.*OU ?= ?([A-Z0-9]{10}).*/\1/')

read -rp "Email of your Apple account: " apple_id
read -rsp "App-specific password: " notary_password; echo
echo "Asking Apple whether that works..."
xcrun notarytool history --apple-id "$apple_id" --team-id "$team" --password "$notary_password" > /dev/null

save() { gh secret set "$1" --repo "$repository"; }
base64 < "$file" | tr -d '\n' | save MAC_CERTIFICATE
printf %s "$certificate_password" | save MAC_CERTIFICATE_PASSWORD
printf %s "$apple_id" | save MAC_NOTARY_APPLE_ID
printf %s "$team" | save MAC_NOTARY_TEAM_ID
printf %s "$notary_password" | save MAC_NOTARY_PASSWORD
echo "Done. The next release is signed. You can delete $file now."
