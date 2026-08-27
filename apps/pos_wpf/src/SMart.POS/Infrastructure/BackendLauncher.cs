using System.Diagnostics;
using System.IO;
using System.Net.Sockets;

namespace SMart.POS.Infrastructure;

/// <summary>
/// When the POS starts, make sure the shared backend is up too:
///   • Rust API      → 127.0.0.1:8000
///   • Admin panel   → http://localhost:4173 (vite preview)
/// PostgreSQL runs as a Windows service and starts with the machine.
/// Everything is started hidden and fire-and-forget; failures never block billing.
/// </summary>
public static class BackendLauncher
{
    private const int ApiPort = 8000;
    private const int AdminPort = 4173;

    public static void LaunchAll()
    {
        try
        {
            var root = FindRepoRoot();
            if (root is null)
            {
                return; // exe moved out of the repo — nothing to launch
            }

            if (!IsPortOpen(ApiPort))
            {
                StartApi(Path.Combine(root, "services", "rust_api"));
            }

            if (!IsPortOpen(AdminPort))
            {
                StartAdminPreview(Path.Combine(root, "apps", "admin_react"));
            }
        }
        catch
        {
            // Never crash the POS because helper services failed to launch.
        }
    }

    private static string? FindRepoRoot()
    {
        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        for (var i = 0; i < 14 && dir is not null; i++)
        {
            var apiExe = Path.Combine(dir.FullName, "services", "rust_api", "target", "release", "rust_api.exe");
            var adminDir = Path.Combine(dir.FullName, "apps", "admin_react");
            if (File.Exists(apiExe) && Directory.Exists(adminDir))
            {
                return dir.FullName;
            }

            dir = dir.Parent;
        }

        return null;
    }

    private static void StartApi(string apiDir)
    {
        var exe = Path.Combine(apiDir, "target", "release", "rust_api.exe");
        if (!File.Exists(exe))
        {
            return;
        }

        var psi = new ProcessStartInfo
        {
            FileName = exe,
            WorkingDirectory = apiDir,
            UseShellExecute = false,
            CreateNoWindow = true,
            WindowStyle = ProcessWindowStyle.Hidden,
        };
        psi.EnvironmentVariables["PORT"] = ApiPort.ToString();
        Process.Start(psi);
    }

    private static void StartAdminPreview(string adminDir)
    {
        if (!Directory.Exists(Path.Combine(adminDir, "dist")))
        {
            return; // never built — skip silently
        }

        var psi = new ProcessStartInfo
        {
            FileName = "cmd.exe",
            Arguments = "/c npm run preview -- --port 4173 --strictPort",
            WorkingDirectory = adminDir,
            UseShellExecute = false,
            CreateNoWindow = true,
        };
        Process.Start(psi);
    }

    private static bool IsPortOpen(int port)
    {
        try
        {
            using var client = new TcpClient();
            var async = client.BeginConnect("127.0.0.1", port, null, null);
            var ok = async.AsyncWaitHandle.WaitOne(TimeSpan.FromMilliseconds(300));
            if (ok && client.Connected)
            {
                client.EndConnect(async);
                return true;
            }

            return false;
        }
        catch
        {
            return false;
        }
    }
}
