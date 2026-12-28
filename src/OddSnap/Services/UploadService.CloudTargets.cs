using System.IO;
using System.Net;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Threading;
using FluentFTP;
using Renci.SshNet;

namespace OddSnap.Services;

public static partial class UploadService
{
    private static async Task<UploadResult> UploadDropbox(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(s.DropboxAccessToken))
            return new UploadResult { Error = "Dropbox access token not configured" };

        string remotePath = $"/{(string.IsNullOrWhiteSpace(s.DropboxPathPrefix) ? "OddSnap" : s.DropboxPathPrefix.Trim('/'))}/{Path.GetFileName(filePath)}";

        using var uploadReq = new HttpRequestMessage(HttpMethod.Post, "https://content.dropboxapi.com/2/files/upload");
        uploadReq.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.DropboxAccessToken);
        uploadReq.Headers.TryAddWithoutValidation("Dropbox-API-Arg", JsonSerializer.Serialize(new { path = remotePath, mode = "add", autorename = true, mute = false }));
        uploadReq.Headers.TryAddWithoutValidation("Content-Type", "application/octet-stream");
        uploadReq.Content = CreateFileStreamContent(filePath);
        using var uploadResp = await SendFileRequestAsync(uploadReq, cancellationToken);
        if (!uploadResp.IsSuccessStatusCode)
        {
            var uploadBody = await ReadUploadResponseTextAsync(uploadResp, cancellationToken);
            return new UploadResult { Error = BuildHttpError("Dropbox upload", uploadResp, uploadBody, TryParseJson(uploadBody)) };
        }

        // Dropbox renames a file when there already is one with that name. The link has to be for the new one.
        var uploaded = TryParseJson(await ReadUploadResponseTextAsync(uploadResp, cancellationToken));
        remotePath = TextOf(Field(uploaded, "path_lower")) ?? TextOf(Field(uploaded, "id")) ?? remotePath;

        using var shareReq = new HttpRequestMessage(HttpMethod.Post, "https://api.dropboxapi.com/2/sharing/create_shared_link_with_settings");
        shareReq.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.DropboxAccessToken);
        shareReq.Content = new StringContent(JsonSerializer.Serialize(new { path = remotePath }), Encoding.UTF8, "application/json");
        using var shareResp = await SendUploadRequestAsync(shareReq, cancellationToken);
        var shareBody = await ReadUploadResponseTextAsync(shareResp, cancellationToken);
        if (!shareResp.IsSuccessStatusCode && shareBody.Contains("shared_link_already_exists"))
        {
            using var listReq = new HttpRequestMessage(HttpMethod.Post, "https://api.dropboxapi.com/2/sharing/list_shared_links");
            listReq.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.DropboxAccessToken);
            listReq.Content = new StringContent(JsonSerializer.Serialize(new { path = remotePath, direct_only = true }), Encoding.UTF8, "application/json");
            using var listResp = await SendUploadRequestAsync(listReq, cancellationToken);
            var listBody = await ReadUploadResponseTextAsync(listResp, cancellationToken);
            var listNode = TryParseJson(listBody);
            var existing = listNode?["links"]?.AsArray().FirstOrDefault()?["url"]?.GetValue<string>();
            if (!string.IsNullOrWhiteSpace(existing))
                return new UploadResult { Success = true, Url = GetDropboxRawUrl(existing) };
        }
        else if (shareResp.IsSuccessStatusCode)
        {
            var shareNode = TryParseJson(shareBody);
            var url = shareNode?["url"]?.GetValue<string>();
            if (!string.IsNullOrWhiteSpace(url))
                return new UploadResult { Success = true, Url = GetDropboxRawUrl(url) };
        }

        return new UploadResult { Error = "Dropbox share link creation failed" };
    }

    internal static string GetDropboxRawUrl(string url)
    {
        var uri = new UriBuilder(url);
        var parameters = uri.Query.TrimStart('?').Split('&', StringSplitOptions.RemoveEmptyEntries)
            .Where(parameter =>
            {
                var key = Uri.UnescapeDataString(parameter.Split('=', 2)[0]);
                return !key.Equals("dl", StringComparison.OrdinalIgnoreCase)
                    && !key.Equals("raw", StringComparison.OrdinalIgnoreCase);
            });
        uri.Query = string.Join("&", parameters.Append("raw=1"));
        return uri.Uri.AbsoluteUri;
    }

    private static async Task<UploadResult> UploadGoogleDrive(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(s.GoogleDriveAccessToken))
            return new UploadResult { Error = "Google Drive access token not configured" };

        var mimeType = GetUploadContentType(filePath);
        var metadata = BuildGoogleDriveMetadata(filePath, s);
        var fileSize = new FileInfo(filePath).Length;
        var id = fileSize <= 5L * 1024 * 1024
            ? await UploadGoogleDriveMultipart(filePath, s, metadata, mimeType, cancellationToken).ConfigureAwait(false)
            : await UploadGoogleDriveResumable(filePath, s, metadata, mimeType, fileSize, cancellationToken).ConfigureAwait(false);

        if (!id.Success)
            return id.Result;

        using var permReq = new HttpRequestMessage(HttpMethod.Post, $"https://www.googleapis.com/drive/v3/files/{id.FileId}/permissions");
        permReq.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.GoogleDriveAccessToken);
        permReq.Content = new StringContent("{\"role\":\"reader\",\"type\":\"anyone\"}", Encoding.UTF8, "application/json");
        using var permResp = await SendUploadRequestAsync(permReq, cancellationToken);
        var permBody = await ReadUploadResponseTextAsync(permResp, cancellationToken);
        if (!permResp.IsSuccessStatusCode)
            return new UploadResult { Error = BuildHttpError("Google Drive permissions", permResp, permBody, TryParseJson(permBody)) };

        return new UploadResult { Success = true, Url = $"https://drive.google.com/file/d/{id.FileId}/view" };
    }

    private static JsonObject BuildGoogleDriveMetadata(string filePath, UploadSettings s)
    {
        var metadata = new JsonObject { ["name"] = Path.GetFileName(filePath) };
        if (!string.IsNullOrWhiteSpace(s.GoogleDriveFolderId))
            metadata["parents"] = new JsonArray(s.GoogleDriveFolderId);

        return metadata;
    }

    private static async Task<GoogleDriveUploadId> UploadGoogleDriveMultipart(string filePath, UploadSettings s, JsonObject metadata, string mimeType, CancellationToken cancellationToken)
    {
        using var content = new MultipartFormDataContent("foo_bar_baz");
        content.Add(new StringContent(metadata.ToJsonString(), Encoding.UTF8, "application/json"), "metadata");
        content.Add(CreateFileStreamContent(filePath, mimeType), "file", Path.GetFileName(filePath));

        using var req = new HttpRequestMessage(HttpMethod.Post, "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,webViewLink,webContentLink");
        req.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.GoogleDriveAccessToken);
        req.Content = content;
        using var resp = await SendUploadRequestAsync(req, cancellationToken);
        var body = await ReadUploadResponseTextAsync(resp, cancellationToken);
        if (!resp.IsSuccessStatusCode)
            return GoogleDriveUploadId.Fail(BuildHttpError("Google Drive upload", resp, body, TryParseJson(body)));

        var node = TryParseJson(body);
        var id = node?["id"]?.GetValue<string>();
        if (string.IsNullOrWhiteSpace(id))
            return GoogleDriveUploadId.Fail("Google Drive returned no file ID");

        return GoogleDriveUploadId.Ok(id);
    }

    private static async Task<GoogleDriveUploadId> UploadGoogleDriveResumable(string filePath, UploadSettings s, JsonObject metadata, string mimeType, long fileSize, CancellationToken cancellationToken)
    {
        using var startReq = new HttpRequestMessage(HttpMethod.Post, "https://www.googleapis.com/upload/drive/v3/files?uploadType=resumable&fields=id");
        startReq.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.GoogleDriveAccessToken);
        startReq.Headers.TryAddWithoutValidation("X-Upload-Content-Type", mimeType);
        startReq.Headers.TryAddWithoutValidation("X-Upload-Content-Length", fileSize.ToString());
        startReq.Content = new StringContent(metadata.ToJsonString(), Encoding.UTF8, "application/json");
        using var startResp = await SendUploadRequestAsync(startReq, cancellationToken);
        var startBody = await ReadUploadResponseTextAsync(startResp, cancellationToken);
        if (!startResp.IsSuccessStatusCode)
            return GoogleDriveUploadId.Fail(BuildHttpError("Google Drive upload session", startResp, startBody, TryParseJson(startBody)));

        if (startResp.Headers.Location is null)
            return GoogleDriveUploadId.Fail("Google Drive did not return an upload session URL.");

        using var uploadReq = new HttpRequestMessage(HttpMethod.Put, startResp.Headers.Location);
        uploadReq.Content = CreateFileStreamContent(filePath, mimeType);
        uploadReq.Content.Headers.ContentType = MediaTypeHeaderValue.Parse(mimeType);
        using var uploadResp = await SendUploadRequestAsync(uploadReq, cancellationToken);
        var uploadBody = await ReadUploadResponseTextAsync(uploadResp, cancellationToken);
        if (!uploadResp.IsSuccessStatusCode)
            return GoogleDriveUploadId.Fail(BuildHttpError("Google Drive resumable upload", uploadResp, uploadBody, TryParseJson(uploadBody)));

        var node = TryParseJson(uploadBody);
        var id = node?["id"]?.GetValue<string>();
        return string.IsNullOrWhiteSpace(id)
            ? GoogleDriveUploadId.Fail("Google Drive returned no file ID")
            : GoogleDriveUploadId.Ok(id);
    }

    private sealed record GoogleDriveUploadId(bool Success, string FileId, UploadResult Result)
    {
        public static GoogleDriveUploadId Ok(string id) => new(true, id, new UploadResult());
        public static GoogleDriveUploadId Fail(string error) => new(false, "", new UploadResult { Error = error });
    }

    /// <summary>File names can hold #, % and ?, which mean something else in an address.</summary>
    internal static string EscapePath(string path) => string.Join('/', path.Split('/').Select(Uri.EscapeDataString));

    private static async Task<UploadResult> UploadOneDrive(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(s.OneDriveAccessToken))
            return new UploadResult { Error = "OneDrive access token not configured" };

        string folder = string.IsNullOrWhiteSpace(s.OneDriveFolder) ? "OddSnap" : s.OneDriveFolder.Trim('/');
        string url = $"https://graph.microsoft.com/v1.0/me/drive/root:/{EscapePath(folder)}/{Uri.EscapeDataString(Path.GetFileName(filePath))}:/content";

        using var req = new HttpRequestMessage(HttpMethod.Put, url);
        req.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.OneDriveAccessToken);
        req.Content = CreateFileStreamContent(filePath);
        using var resp = await SendUploadRequestAsync(req, cancellationToken);
        var body = await ReadUploadResponseTextAsync(resp, cancellationToken);
        if (!resp.IsSuccessStatusCode)
            return new UploadResult { Error = BuildHttpError("OneDrive upload", resp, body, TryParseJson(body)) };

        var node = TryParseJson(body);
        var itemId = node?["id"]?.GetValue<string>();
        if (string.IsNullOrWhiteSpace(itemId))
            return new UploadResult { Error = "OneDrive returned no item ID" };

        using var shareReq = new HttpRequestMessage(HttpMethod.Post, $"https://graph.microsoft.com/v1.0/me/drive/items/{itemId}/createLink");
        shareReq.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.OneDriveAccessToken);
        shareReq.Content = new StringContent("{\"type\":\"view\",\"scope\":\"anonymous\"}", Encoding.UTF8, "application/json");
        using var shareResp = await SendUploadRequestAsync(shareReq, cancellationToken);
        var shareBody = await ReadUploadResponseTextAsync(shareResp, cancellationToken);
        if (!shareResp.IsSuccessStatusCode)
            return new UploadResult { Error = BuildHttpError("OneDrive share", shareResp, shareBody, TryParseJson(shareBody)) };
        var shareNode = TryParseJson(shareBody);
        var link = shareNode?["link"]?["webUrl"]?.GetValue<string>();
        return !string.IsNullOrWhiteSpace(link)
            ? new UploadResult { Success = true, Url = link }
            : new UploadResult { Error = "OneDrive returned no share URL" };
    }

    private static async Task<UploadResult> UploadAzureBlob(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(s.AzureBlobSasUrl))
            return new UploadResult { Error = "Azure Blob SAS base URL not configured" };

        if (!TryBuildAzureBlobUrls(s.AzureBlobSasUrl, Path.GetFileName(filePath), out var url, out var publicUrl, out var error))
            return new UploadResult { Error = error };

        using var req = new HttpRequestMessage(HttpMethod.Put, url);
        req.Headers.TryAddWithoutValidation("x-ms-blob-type", "BlockBlob");
        req.Content = CreateFileStreamContent(filePath, GetUploadContentType(filePath));
        using var resp = await SendFileRequestAsync(req, cancellationToken);
        if (!resp.IsSuccessStatusCode)
        {
            var body = await ReadUploadResponseTextAsync(resp, cancellationToken);
            return new UploadResult { Error = BuildHttpError("Azure Blob", resp, body, TryParseJson(body)) };
        }
        return new UploadResult { Success = true, Url = publicUrl };
    }

    private static bool TryBuildAzureBlobUrls(string sasBaseUrl, string fileName, out string uploadUrl, out string publicUrl, out string error)
    {
        uploadUrl = "";
        publicUrl = "";
        error = "";

        if (!Uri.TryCreate(sasBaseUrl.Trim(), UriKind.Absolute, out var baseUri) ||
            baseUri.Scheme != Uri.UriSchemeHttps)
        {
            error = "Azure Blob SAS URL must be an HTTPS URL.";
            return false;
        }

        var builder = new UriBuilder(baseUri);
        var basePath = builder.Path.TrimEnd('/');
        builder.Path = string.IsNullOrWhiteSpace(basePath)
            ? Uri.EscapeDataString(fileName)
            : $"{basePath}/{Uri.EscapeDataString(fileName)}";

        uploadUrl = builder.Uri.AbsoluteUri;

        builder.Query = "";
        publicUrl = builder.Uri.AbsoluteUri;
        return true;
    }

    private static async Task<UploadResult> UploadGitHub(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(s.GitHubToken) || string.IsNullOrWhiteSpace(s.GitHubRepo))
            return new UploadResult { Error = "GitHub token or repo not configured" };

        string path = string.IsNullOrWhiteSpace(s.GitHubPathPrefix)
            ? Path.GetFileName(filePath)
            : $"{s.GitHubPathPrefix.Trim('/')}/{Path.GetFileName(filePath)}";
        path = string.Join('/', path.Split('/').Select(Uri.EscapeDataString));
        string apiUrl = $"https://api.github.com/repos/{s.GitHubRepo}/contents/{path}";
        string branch = string.IsNullOrWhiteSpace(s.GitHubBranch) ? "main" : s.GitHubBranch;

        HttpRequestMessage Request(HttpMethod method, string url)
        {
            var request = new HttpRequestMessage(method, url);
            request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", s.GitHubToken);
            request.Headers.TryAddWithoutValidation("X-GitHub-Api-Version", "2022-11-28");
            return request;
        }

        string? replacedSha = null;
        while (true)
        {
            using var req = Request(HttpMethod.Put, apiUrl);
            req.Content = new GitHubContentsUploadContent(filePath, $"Upload {Path.GetFileName(filePath)}", branch, replacedSha);
            using var resp = await SendUploadRequestAsync(req, cancellationToken);
            if (resp.IsSuccessStatusCode)
                return new UploadResult { Success = true, Url = $"https://raw.githubusercontent.com/{s.GitHubRepo}/{branch}/{path}" };

            var body = await ReadUploadResponseTextAsync(resp, cancellationToken);
            if (resp.StatusCode == HttpStatusCode.UnprocessableEntity && replacedSha is null)
            {
                // It was uploaded before, and edited since. GitHub wants to know which version is replaced.
                using var lookup = Request(HttpMethod.Get, $"{apiUrl}?ref={Uri.EscapeDataString(branch)}");
                using var existing = await SendUploadRequestAsync(lookup, cancellationToken);
                if (existing.IsSuccessStatusCode)
                    replacedSha = TextOf(Field(TryParseJson(await HttpContentReader.ReadLimitedStringAsync(existing.Content, MaxGitHubFileResponseBytes, cancellationToken)), "sha"));
                if (replacedSha is not null)
                    continue;
            }

            return new UploadResult { Error = BuildHttpError("GitHub", resp, body, TryParseJson(body)) };
        }
    }

    // Files up to 1 MB come with their content, in base64.
    private const long MaxGitHubFileResponseBytes = 4L * 1024 * 1024;

    internal sealed class GitHubContentsUploadContent : HttpContent
    {
        private readonly string _filePath;
        private readonly string _prefix;
        private readonly string _suffix;

        public GitHubContentsUploadContent(string filePath, string message, string branch, string? replacedSha)
        {
            _filePath = filePath;
            _prefix = "{\"message\":" + JsonSerializer.Serialize(message) + ",\"content\":\"";
            _suffix = "\",\"branch\":" + JsonSerializer.Serialize(branch) +
                (replacedSha is null ? "" : ",\"sha\":" + JsonSerializer.Serialize(replacedSha)) + "}";
            Headers.ContentType = MediaTypeHeaderValue.Parse("application/json");
        }

        protected override Task SerializeToStreamAsync(Stream stream, TransportContext? context) =>
            SerializeToStreamAsync(stream, context, CancellationToken.None);

        protected override async Task SerializeToStreamAsync(Stream stream, TransportContext? context, CancellationToken cancellationToken)
        {
            await WriteUtf8Async(stream, _prefix, cancellationToken).ConfigureAwait(false);
            await using (var input = new FileStream(_filePath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete, 128 * 1024, useAsync: true))
            using (var transform = new ToBase64Transform())
            using (var base64Stream = new CryptoStream(stream, transform, CryptoStreamMode.Write, leaveOpen: true))
            {
                await input.CopyToAsync(base64Stream, 128 * 1024, cancellationToken).ConfigureAwait(false);
                base64Stream.FlushFinalBlock();
            }

            await WriteUtf8Async(stream, _suffix, cancellationToken).ConfigureAwait(false);
        }

        protected override bool TryComputeLength(out long length)
        {
            try
            {
                var fileLength = new FileInfo(_filePath).Length;
                var encodedLength = ((fileLength + 2) / 3) * 4;
                length = Encoding.UTF8.GetByteCount(_prefix) + encodedLength + Encoding.UTF8.GetByteCount(_suffix);
                return true;
            }
            catch
            {
                length = -1;
                return false;
            }
        }

        private static Task WriteUtf8Async(Stream stream, string value, CancellationToken cancellationToken)
        {
            var bytes = Encoding.UTF8.GetBytes(value);
            return stream.WriteAsync(bytes, cancellationToken).AsTask();
        }
    }

    private static async Task<UploadResult> UploadImmich(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(s.ImmichBaseUrl) || string.IsNullOrWhiteSpace(s.ImmichApiKey))
            return new UploadResult { Error = "Immich base URL or API key not configured" };

        using var content = new MultipartFormDataContent();
        var fileInfo = new FileInfo(filePath);
        var createdAt = new DateTimeOffset(fileInfo.CreationTimeUtc == DateTime.MinValue ? fileInfo.LastWriteTimeUtc : fileInfo.CreationTimeUtc, TimeSpan.Zero);
        var modifiedAt = new DateTimeOffset(fileInfo.LastWriteTimeUtc, TimeSpan.Zero);
        content.Add(new StringContent($"{Environment.MachineName}-{Path.GetFullPath(filePath)}-{fileInfo.Length}-{fileInfo.LastWriteTimeUtc.Ticks}"), "deviceAssetId");
        content.Add(new StringContent("OddSnap"), "deviceId");
        content.Add(new StringContent(createdAt.ToString("O")), "fileCreatedAt");
        content.Add(new StringContent(modifiedAt.ToString("O")), "fileModifiedAt");
        content.Add(new StringContent(Path.GetFileName(filePath)), "filename");
        content.Add(CreateFileStreamContent(filePath), "assetData", Path.GetFileName(filePath));

        using var req = new HttpRequestMessage(HttpMethod.Post, s.ImmichBaseUrl.TrimEnd('/') + "/api/assets");
        req.Headers.TryAddWithoutValidation("x-api-key", s.ImmichApiKey);
        req.Content = content;
        using var resp = await SendUploadRequestAsync(req, cancellationToken);
        var body = await ReadUploadResponseTextAsync(resp, cancellationToken);
        if (!resp.IsSuccessStatusCode)
            return new UploadResult { Error = BuildHttpError("Immich upload", resp, body, TryParseJson(body)) };

        var node = TryParseJson(body);
        var id = node?["id"]?.GetValue<string>();
        return !string.IsNullOrWhiteSpace(id)
            ? new UploadResult { Success = true, Url = s.ImmichBaseUrl.TrimEnd('/') + "/photos/" + id }
            : new UploadResult { Error = "Immich returned no asset ID" };
    }

    private static string GetUploadContentType(string filePath)
    {
        return Path.GetExtension(filePath).ToLowerInvariant() switch
        {
            ".png" => "image/png",
            ".jpg" or ".jpeg" => "image/jpeg",
            ".gif" => "image/gif",
            ".bmp" => "image/bmp",
            ".webp" => "image/webp",
            ".mp4" => "video/mp4",
            ".webm" => "video/webm",
            ".mkv" => "video/x-matroska",
            _ => "application/octet-stream"
        };
    }

    private static async Task<UploadResult> UploadFtp(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        if (string.IsNullOrWhiteSpace(s.FtpUrl) || string.IsNullOrWhiteSpace(s.FtpUsername))
            return new UploadResult { Error = "FTP URL or username not configured" };

        var rawUrl = s.FtpUrl.Trim();
        if (!rawUrl.Contains("://", StringComparison.Ordinal))
            rawUrl = "ftp://" + rawUrl;

        if (!Uri.TryCreate(rawUrl.EndsWith('/') ? rawUrl : rawUrl + "/", UriKind.Absolute, out var baseUri) ||
            baseUri.Scheme is not ("ftp" or "ftps"))
        {
            return new UploadResult { Error = "FTP URL must be a valid ftp:// or ftps:// address." };
        }

        string fileName = Path.GetFileName(filePath);
        string remotePath = Uri.UnescapeDataString(baseUri.AbsolutePath).TrimEnd('/') + "/" + fileName;
        string url = new Uri(baseUri, Uri.EscapeDataString(fileName)).AbsoluteUri;

        var config = new FtpConfig
        {
            EncryptionMode = FtpEncryptionMode.Explicit,
            DataConnectionType = FtpDataConnectionType.AutoPassive
        };

        using var client = new AsyncFtpClient(baseUri.Host, s.FtpUsername, s.FtpPassword ?? string.Empty, baseUri.Port > 0 ? baseUri.Port : 21, config);
        cancellationToken.ThrowIfCancellationRequested();
        await client.Connect(cancellationToken);
        cancellationToken.ThrowIfCancellationRequested();
        await client.UploadFile(filePath, remotePath, FtpRemoteExists.Overwrite, createRemoteDir: true, token: cancellationToken);
        cancellationToken.ThrowIfCancellationRequested();
        await client.Disconnect();

        return new UploadResult
        {
            Success = true,
            Url = string.IsNullOrWhiteSpace(s.FtpPublicUrl) ? url : s.FtpPublicUrl.TrimEnd('/') + "/" + Uri.EscapeDataString(fileName)
        };
    }

    private static Task<UploadResult> UploadSftp(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        return Task.Run(() =>
        {
            cancellationToken.ThrowIfCancellationRequested();
            if (string.IsNullOrWhiteSpace(s.SftpHost) || string.IsNullOrWhiteSpace(s.SftpUsername))
                return new UploadResult { Error = "SFTP host or username not configured" };
            if (!TryNormalizeSftpFingerprint(s.SftpHostKeyFingerprint, out var expectedFingerprint))
                return new UploadResult { Error = "SFTP host key fingerprint not configured or invalid (expected 64 hex chars)." };

            using var client = new SftpClient(s.SftpHost, s.SftpPort <= 0 ? 22 : s.SftpPort, s.SftpUsername, s.SftpPassword ?? string.Empty);
            client.HostKeyReceived += (_, e) =>
            {
                var actual = Convert.ToHexString(SHA256.HashData(e.HostKey));
                e.CanTrust = string.Equals(actual, expectedFingerprint, StringComparison.OrdinalIgnoreCase);
            };
            cancellationToken.ThrowIfCancellationRequested();
            client.Connect();
            cancellationToken.ThrowIfCancellationRequested();
            string remoteDir = string.IsNullOrWhiteSpace(s.SftpRemotePath) ? "/" : s.SftpRemotePath;
            string remotePath = remoteDir.TrimEnd('/') + "/" + Path.GetFileName(filePath);
            using var fs = File.OpenRead(filePath);
            cancellationToken.ThrowIfCancellationRequested();
            try
            {
                using var stop = cancellationToken.Register(client.Disconnect);
                client.UploadFile(fs, remotePath, true);
            }
            catch (Exception ex) when (cancellationToken.IsCancellationRequested && ex is not OperationCanceledException)
            {
                throw new OperationCanceledException("The upload was stopped.", ex, cancellationToken);
            }
            cancellationToken.ThrowIfCancellationRequested();
            client.Disconnect();
            string publicUrl = string.IsNullOrWhiteSpace(s.SftpPublicUrl)
                ? $"sftp://{s.SftpHost}{EscapePath(remotePath)}"
                : s.SftpPublicUrl.TrimEnd('/') + "/" + Uri.EscapeDataString(Path.GetFileName(filePath));
            return new UploadResult { Success = true, Url = publicUrl };
        }, cancellationToken);
    }

    private static bool TryNormalizeSftpFingerprint(string? fingerprint, out string normalized)
    {
        normalized = string.Empty;
        if (string.IsNullOrWhiteSpace(fingerprint))
            return false;

        normalized = new string(fingerprint.Where(Uri.IsHexDigit).ToArray()).ToUpperInvariant();
        return normalized.Length == 64;
    }

    private static async Task<UploadResult> UploadWebDav(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(s.WebDavUrl) || string.IsNullOrWhiteSpace(s.WebDavUsername))
            return new UploadResult { Error = "WebDAV URL or username not configured" };

        string url = s.WebDavUrl.TrimEnd('/') + "/" + Uri.EscapeDataString(Path.GetFileName(filePath));
        using var req = new HttpRequestMessage(HttpMethod.Put, url);
        var auth = Convert.ToBase64String(Encoding.UTF8.GetBytes($"{s.WebDavUsername}:{s.WebDavPassword}"));
        req.Headers.Authorization = new AuthenticationHeaderValue("Basic", auth);
        req.Content = CreateFileStreamContent(filePath);
        using var resp = await SendFileRequestAsync(req, cancellationToken);
        if (!resp.IsSuccessStatusCode)
        {
            var body = await ReadUploadResponseTextAsync(resp, cancellationToken);
            return new UploadResult { Error = BuildHttpError("WebDAV upload", resp, body, TryParseJson(body)) };
        }
        return new UploadResult { Success = true, Url = string.IsNullOrWhiteSpace(s.WebDavPublicUrl) ? url : s.WebDavPublicUrl.TrimEnd('/') + "/" + Uri.EscapeDataString(Path.GetFileName(filePath)) };
    }

    // ─── S3-Compatible (AWS S3, Cloudflare R2, Backblaze B2, etc.) ──

    internal static async Task<UploadResult> UploadS3(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        if (string.IsNullOrWhiteSpace(s.S3Endpoint) || string.IsNullOrWhiteSpace(s.S3Bucket) ||
            string.IsNullOrWhiteSpace(s.S3AccessKey) || string.IsNullOrWhiteSpace(s.S3SecretKey))
            return new UploadResult { Error = "S3 configuration incomplete (endpoint, bucket, access key, secret key required)" };

        string contentType = GetUploadContentType(filePath);

        string key = BuildS3ObjectKey(filePath, s);

        string region = string.IsNullOrWhiteSpace(s.S3Region) ? "auto" : s.S3Region;
        string endpoint = s.S3Endpoint.TrimEnd('/');
        string host = BuildS3SigningHost(endpoint);

        // Build the URL
        string objectUrl = endpoint.Contains("://")
            ? $"{endpoint}/{s.S3Bucket}/{key}"
            : $"https://{endpoint}/{s.S3Bucket}/{key}";

        // AWS Signature v4
        string dateStamp = DateTime.UtcNow.ToString("yyyyMMdd", System.Globalization.CultureInfo.InvariantCulture);
        string amzDate = DateTime.UtcNow.ToString("yyyyMMddTHHmmssZ", System.Globalization.CultureInfo.InvariantCulture);
        // Hashing a long recording takes a while, so not on the UI thread. The file can be deleted meanwhile, as during the upload.
        string payloadHash = await Task.Run(() =>
        {
            using var hashStream = new FileStream(filePath, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete);
            return HashHex(hashStream);
        }, cancellationToken);
        cancellationToken.ThrowIfCancellationRequested();

        string canonicalUri = $"/{s.S3Bucket}/{key}";
        string canonicalQueryString = "";
        string canonicalHeaders =
            $"content-type:{contentType}\n" +
            $"host:{host}\n" +
            $"x-amz-content-sha256:{payloadHash}\n" +
            $"x-amz-date:{amzDate}\n";
        string signedHeaders = "content-type;host;x-amz-content-sha256;x-amz-date";
        string canonicalRequest =
            $"PUT\n{canonicalUri}\n{canonicalQueryString}\n{canonicalHeaders}\n{signedHeaders}\n{payloadHash}";

        string credentialScope = $"{dateStamp}/{region}/s3/aws4_request";
        string stringToSign =
            $"AWS4-HMAC-SHA256\n{amzDate}\n{credentialScope}\n{HashHex(Encoding.UTF8.GetBytes(canonicalRequest))}";

        byte[] signingKey = GetSignatureKey(s.S3SecretKey, dateStamp, region, "s3");
        string signature = HmacHex(signingKey, stringToSign);
        string authHeader =
            $"AWS4-HMAC-SHA256 Credential={s.S3AccessKey}/{credentialScope}, SignedHeaders={signedHeaders}, Signature={signature}";

        using var request = new HttpRequestMessage(HttpMethod.Put, objectUrl);
        request.Content = CreateFileStreamContent(filePath, contentType);
        request.Content.Headers.ContentType = MediaTypeHeaderValue.Parse(contentType);
        request.Headers.TryAddWithoutValidation("x-amz-date", amzDate);
        request.Headers.TryAddWithoutValidation("x-amz-content-sha256", payloadHash);
        request.Headers.TryAddWithoutValidation("Authorization", authHeader);

        // Amazon answers early. Some that copy it don't (R2), or refuse the signature then (Linode).
        using var resp = IsAmazonHost(request.RequestUri!.Host)
            ? await SendFileRequestAsync(request, cancellationToken)
            : await SendUploadRequestAsync(request, cancellationToken);
        if (resp.IsSuccessStatusCode)
        {
            // Build public URL
            string publicUrl = !string.IsNullOrWhiteSpace(s.S3PublicUrl)
                ? $"{s.S3PublicUrl.TrimEnd('/')}/{key}"
                : objectUrl;
            return new UploadResult { Success = true, Url = publicUrl };
        }

        var body = await ReadUploadResponseTextAsync(resp, cancellationToken);
        return new UploadResult { Error = $"S3 error ({resp.StatusCode}): {body[..Math.Min(body.Length, 200)]}" };
    }

    internal static bool IsAmazonHost(string host) =>
        host.EndsWith(".amazonaws.com", StringComparison.OrdinalIgnoreCase) ||
        host.EndsWith(".amazonaws.com.cn", StringComparison.OrdinalIgnoreCase);

    private static string BuildS3ObjectKey(string filePath, UploadSettings s)
    {
        var ext = Path.GetExtension(filePath).ToLowerInvariant();
        var fileName = string.Create(System.Globalization.CultureInfo.InvariantCulture, $"{DateTime.UtcNow:yyyyMMdd_HHmmss}_{Guid.NewGuid():N}{ext}");
        return string.IsNullOrWhiteSpace(s.S3PathPrefix)
            ? $"oddsnap/{fileName}"
            : $"{s.S3PathPrefix.TrimEnd('/')}/oddsnap/{fileName}";
    }

    internal static string BuildS3SigningHost(string endpoint)
    {
        if (!endpoint.Contains("://", StringComparison.Ordinal))
            return endpoint.TrimEnd('/');

        var uri = new Uri(endpoint);
        return uri.IsDefaultPort ? uri.Host : $"{uri.Host}:{uri.Port}";
    }

    private static string HashHex(byte[] data)
    {
        var hash = SHA256.HashData(data);
        return Convert.ToHexStringLower(hash);
    }

    private static string HashHex(Stream stream)
    {
        var hash = SHA256.HashData(stream);
        return Convert.ToHexStringLower(hash);
    }

    private static byte[] HmacSha256(byte[] key, string data)
    {
        using var hmac = new HMACSHA256(key);
        return hmac.ComputeHash(Encoding.UTF8.GetBytes(data));
    }

    private static string HmacHex(byte[] key, string data) =>
        Convert.ToHexStringLower(HmacSha256(key, data));

    private static byte[] GetSignatureKey(string secretKey, string dateStamp, string region, string service)
    {
        byte[] kDate = HmacSha256(Encoding.UTF8.GetBytes("AWS4" + secretKey), dateStamp);
        byte[] kRegion = HmacSha256(kDate, region);
        byte[] kService = HmacSha256(kRegion, service);
        return HmacSha256(kService, "aws4_request");
    }

    // ─── Custom HTTP uploader ────────────────────────────────────────

    private static async Task<UploadResult> UploadCustom(string filePath, UploadSettings s, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(s.CustomUploadUrl))
            return new UploadResult { Error = "Custom upload URL not configured" };

        using var content = new MultipartFormDataContent();
        string fieldName = string.IsNullOrWhiteSpace(s.CustomFileFormName) ? "file" : s.CustomFileFormName;
        content.Add(CreateFileStreamContent(filePath), fieldName, Path.GetFileName(filePath));

        using var request = new HttpRequestMessage(HttpMethod.Post, s.CustomUploadUrl);
        request.Content = content;
        if (!string.IsNullOrWhiteSpace(s.CustomHeaders))
        {
            foreach (var line in SplitCustomHeaders(s.CustomHeaders))
            {
                if (!TryApplyCustomUploadHeader(request, line, out var error))
                    return new UploadResult { Error = error };
            }
        }

        using var resp = await SendUploadRequestAsync(request, cancellationToken);
        var body = await ReadUploadResponseTextAsync(resp, cancellationToken);
        var node = TryParseJson(body);
        if (!resp.IsSuccessStatusCode)
            return new UploadResult { Error = BuildHttpError("Custom upload", resp, body, node), IsRateLimit = (int)resp.StatusCode == 429 };

        string? url = null;
        if (!string.IsNullOrWhiteSpace(s.CustomResponseUrlPath))
        {
            try
            {
                var pathParts = s.CustomResponseUrlPath.Split('.');
                JsonNode? current = node;
                foreach (var part in pathParts)
                    current = current?[part];
                url = current?.GetValue<string>();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning(
                    "upload.custom-response-path",
                    $"Failed to read custom upload response path '{s.CustomResponseUrlPath}': {ex.Message}",
                    ex);
            }
        }

        url ??= body.Trim();

        if (!string.IsNullOrWhiteSpace(url) && (url.StartsWith("http://") || url.StartsWith("https://")))
            return new UploadResult { Success = true, Url = url };

        var match = Regex.Match(body, @"https?://\S+");
        if (match.Success)
            return new UploadResult { Success = true, Url = match.Value.TrimEnd('"', '\'', '}', ']') };

        return new UploadResult { Error = $"Upload returned: {body[..Math.Min(body.Length, 200)]}" };
    }

    private static readonly HashSet<string> ForbiddenCustomUploadHeaders = new(StringComparer.OrdinalIgnoreCase)
    {
        "Connection",
        "Content-Length",
        "Content-Type",
        "Expect",
        "Host",
        "Keep-Alive",
        "Proxy-Connection",
        "TE",
        "Trailer",
        "Transfer-Encoding",
        "Upgrade"
    };

    /// <summary>The text box ends lines with both characters.</summary>
    internal static string[] SplitCustomHeaders(string headers)
        => headers.Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);

    internal static bool TryValidateCustomUploadHeader(string line, out string name, out string value, out string error)
    {
        name = "";
        value = "";
        error = "";

        if (string.IsNullOrWhiteSpace(line))
            return true;

        if (line.Any(static ch => ch is '\r' or '\n' || char.IsControl(ch)))
        {
            error = "Custom upload headers cannot contain control characters.";
            return false;
        }

        var parts = line.Split(':', 2, StringSplitOptions.TrimEntries);
        if (parts.Length != 2 || string.IsNullOrWhiteSpace(parts[0]))
        {
            error = "Custom upload headers must use Name: Value format.";
            return false;
        }

        name = parts[0];
        value = parts[1];
        if (!IsValidHttpHeaderName(name))
        {
            error = $"Custom upload header '{name}' has an invalid name.";
            return false;
        }

        if (ForbiddenCustomUploadHeaders.Contains(name))
        {
            error = $"Custom upload header '{name}' is managed by OddSnap and cannot be overridden.";
            return false;
        }

        return true;
    }

    private static bool TryApplyCustomUploadHeader(HttpRequestMessage request, string line, out string error)
    {
        if (!TryValidateCustomUploadHeader(line, out var name, out var value, out error))
            return false;

        if (string.IsNullOrWhiteSpace(name))
            return true;

        if (!request.Headers.TryAddWithoutValidation(name, value))
        {
            error = $"Custom upload header '{name}' is not supported for this request.";
            return false;
        }

        return true;
    }

    private static bool IsValidHttpHeaderName(string name)
    {
        foreach (var ch in name)
        {
            bool valid = char.IsAsciiLetterOrDigit(ch) || ch is '!' or '#' or '$' or '%' or '&' or '\'' or '*' or '+' or '-' or '.' or '^' or '_' or '`' or '|' or '~';
            if (!valid)
                return false;
        }

        return true;
    }
}
