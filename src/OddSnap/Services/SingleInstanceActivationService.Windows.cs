using System.Security.Principal;

namespace OddSnap.Services;

public static partial class SingleInstanceActivationService
{
    private static string UserId => WindowsIdentity.GetCurrent().User?.Value ?? Environment.UserName;
}
