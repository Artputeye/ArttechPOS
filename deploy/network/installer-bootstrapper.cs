using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;

internal static class ArttechPosNetworkAgentInstaller
{
    private static readonly string[] PayloadFiles = new string[]
    {
        "install-network-agent.ps1",
        "network-agent.ps1",
        "configure-mdns-windows.ps1",
        "restart-app-after-network.ps1",
        "mdns_responder.exe"
    };

    private static int Main(string[] args)
    {
        string extractionRoot = Path.Combine(Path.GetTempPath(), "ArttechPOSNetworkAgent-" + Guid.NewGuid().ToString("N"));
        try
        {
            Directory.CreateDirectory(extractionRoot);
            Assembly assembly = Assembly.GetExecutingAssembly();
            foreach (string fileName in PayloadFiles)
            {
                string resourceName = "payload." + fileName;
                using (Stream input = assembly.GetManifestResourceStream(resourceName))
                {
                    if (input == null) throw new InvalidOperationException("Installer payload is missing: " + fileName);
                    string destination = Path.Combine(extractionRoot, fileName);
                    using (FileStream output = File.Create(destination)) input.CopyTo(output);
                }
            }

            if (args.Length > 0 && String.Equals(args[0], "--verify-payload", StringComparison.OrdinalIgnoreCase))
            {
                Console.WriteLine("Verified embedded payload files: " + PayloadFiles.Length);
                foreach (string fileName in PayloadFiles) Console.WriteLine(fileName);
                return 0;
            }

            Console.Title = "ArttechPOS Network Agent Setup";
            Console.WriteLine("ArttechPOS Network Agent Setup");
            Console.WriteLine("The installer will ask for the existing ArttechPOS project folder.");
            Console.WriteLine();

            string powershell = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "WindowsPowerShell", "v1.0", "powershell.exe");
            string script = Path.Combine(extractionRoot, "install-network-agent.ps1");
            ProcessStartInfo start = new ProcessStartInfo();
            start.FileName = powershell;
            start.Arguments = "-NoLogo -NoProfile -ExecutionPolicy Bypass -File " + Quote(script) + " -PayloadRoot " + Quote(extractionRoot);
            start.UseShellExecute = false;
            start.CreateNoWindow = false;
            using (Process process = Process.Start(start))
            {
                process.WaitForExit();
                return process.ExitCode;
            }
        }
        catch (Exception error)
        {
            Console.Error.WriteLine("Installer failed: " + error.Message);
            Console.WriteLine("Press Enter to close.");
            Console.ReadLine();
            return 1;
        }
        finally
        {
            try { if (Directory.Exists(extractionRoot)) Directory.Delete(extractionRoot, true); }
            catch { }
        }
    }

    private static string Quote(string value)
    {
        return "\"" + value + "\"";
    }
}
