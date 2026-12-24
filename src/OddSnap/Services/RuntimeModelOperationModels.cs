namespace OddSnap.Services;

public sealed record RuntimeModelInstallResult(
    bool Success,
    string Message,
    string? ModelPath = null,
    string? ReferenceUrl = null);
