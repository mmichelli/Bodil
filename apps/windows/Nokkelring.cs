using System.Runtime.InteropServices;
using System.Text;

namespace Ekorn;

/// A copy of the key to the encrypted copies in Windows' Credential Manager
/// (Legitimasjonsbehandling), as the Linux app keeps one in the keyring.  It lies on the same
/// machine as the key file, so it saves a deleted file, not a lost machine.  The key is never
/// shown, logged or put in an error.
internal static class Nokkelring
{
    private const int Generic = 1, LocalMachine = 2;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct Credential
    {
        public int Flags;
        public int Type;
        public string TargetName;
        public string? Comment;
        public long LastWritten;
        public int CredentialBlobSize;
        public IntPtr CredentialBlob;
        public int Persist;
        public int AttributeCount;
        public IntPtr Attributes;
        public string? TargetAlias;
        public string? UserName;
    }

    [DllImport("advapi32.dll", EntryPoint = "CredWriteW", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool CredWrite(ref Credential credential, int flags);

    [DllImport("advapi32.dll", EntryPoint = "CredReadW", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool CredRead(string target, int type, int flags, out IntPtr credential);

    [DllImport("advapi32.dll")]
    private static extern void CredFree(IntPtr buffer);

    /// Found again by the public part of the key.
    private static string Target(string offentlig) => "Ekorn/krypteringsnokkel/" + offentlig;

    public static bool Put(string offentlig, string innhold, string navn)
    {
        var bytes = Encoding.UTF8.GetBytes(innhold);
        var blob = Marshal.AllocHGlobal(bytes.Length);
        try
        {
            Marshal.Copy(bytes, 0, blob, bytes.Length);
            var c = new Credential
            {
                Type = Generic, TargetName = Target(offentlig), Comment = "Ekorn: " + navn, CredentialBlobSize = bytes.Length,
                CredentialBlob = blob, Persist = LocalMachine, UserName = "ekorn",
            };
            return CredWrite(ref c, 0);
        }
        finally
        {
            Marshal.FreeHGlobal(blob);
        }
    }

    public static string? Get(string offentlig)
    {
        if (!CredRead(Target(offentlig), Generic, 0, out var p)) return null;
        try
        {
            var c = Marshal.PtrToStructure<Credential>(p);
            if (c.CredentialBlobSize <= 0) return null;
            var bytes = new byte[c.CredentialBlobSize];
            Marshal.Copy(c.CredentialBlob, bytes, 0, bytes.Length);
            return Encoding.UTF8.GetString(bytes);
        }
        finally
        {
            CredFree(p);
        }
    }
}
