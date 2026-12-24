namespace OddSnap.Services;

/// <param name="Downloaded">From 0 to 1, or null when that is not known.</param>
/// <param name="Replacing">The download is done and the program itself is being changed.</param>
internal readonly record struct InstallProgress(double? Downloaded, bool Replacing);
