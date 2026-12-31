// BepInEx preloader patcher, installed only for Valheim from the Mac App Store.
//
// Unity makes the folder that holds the game app its working directory, whatever folder the
// game was started from. For Steam that folder also holds BepInEx, and some mods rely on it:
// they open paths like "BepInEx/config/data" relative to the working directory. For the App
// Store build it is /Applications, where the sandbox refuses to create anything. BepInEx is in
// the game's container instead, so move there. Patchers run before any plugin is loaded.
using System;
using System.Collections.Generic;
using System.IO;
using BepInEx;
using BepInEx.Logging;
using Mono.Cecil;

public static class WorkingDirectory
{
    // BepInEx only accepts a patcher that has both of these. Nothing is patched.
    public static IEnumerable<string> TargetDLLs { get { return new string[0]; } }
    public static void Patch(AssemblyDefinition assembly) { }

    public static void Initialize()
    {
        ManualLogSource log = Logger.CreateLogSource("Macheim");
        string root = Path.GetDirectoryName(Paths.BepInExRootPath);
        try
        {
            string before = Directory.GetCurrentDirectory();
            Directory.SetCurrentDirectory(root);
            log.LogInfo("Working directory: " + before + " -> " + Directory.GetCurrentDirectory());
        }
        catch (Exception e)
        {
            log.LogError("Could not change the working directory to " + root + ": " + e.Message);
        }
    }
}
