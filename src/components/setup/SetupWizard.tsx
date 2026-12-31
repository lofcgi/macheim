import { useState, useEffect } from "react";
import { AlertTriangle, ArrowRight, Loader2, Search } from "lucide-react";
import ProgressBar from "../common/ProgressBar";
import { detectGame, installBepinex, getGameStatus } from "../../lib/tauri";
import { useAppStore } from "../../store/appStore";
import GameLocationPicker from "./GameLocationPicker";
import Camp from "../common/Camp";

type Step = "detect" | "bepinex" | "ready";
const steps: Step[] = ["detect", "bepinex", "ready"];

export default function SetupWizard() {
  const setGameStatus = useAppStore((s) => s.setGameStatus);
  const setInitialized = useAppStore((s) => s.setInitialized);

  const [step, setStep] = useState<Step>("detect");
  const [detecting, setDetecting] = useState(true);
  const [gamePath, setGamePath] = useState<string | null>(null);
  const [detectError, setDetectError] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installProgress, setInstallProgress] = useState(0);
  const [installError, setInstallError] = useState<string | null>(null);

  // Step 1: Detect game on mount
  useEffect(() => {
    let cancelled = false;
    async function detect() {
      setDetecting(true);
      setDetectError(null);
      try {
        const status = await detectGame();
        if (cancelled) return;
        setGameStatus(status);
        setGamePath(status.game_path);

        if (status.installed && status.bepinex_installed) {
          setStep("ready");
        } else if (status.installed) {
          setStep("bepinex");
        }
      } catch (err) {
        if (cancelled) return;
        setDetectError(
          `Could not detect Valheim. Make sure it is installed via Steam or the Mac App Store. (${err})`
        );
      } finally {
        if (!cancelled) setDetecting(false);
      }
    }
    detect();
    return () => {
      cancelled = true;
    };
  }, [setGameStatus]);

  // Step 2: Install BepInEx
  const handleInstallBepinex = async () => {
    setInstalling(true);
    setInstallError(null);
    setInstallProgress(0);

    // Simulate progress steps while waiting for the install
    const interval = setInterval(() => {
      setInstallProgress((p) => {
        if (p >= 90) return 90;
        return p + Math.random() * 15;
      });
    }, 400);

    try {
      await installBepinex();
      clearInterval(interval);
      setInstallProgress(100);

      // Re-fetch status
      try {
        const status = await getGameStatus();
        setGameStatus(status);
      } catch {
        // Continue anyway
      }

      setTimeout(() => setStep("ready"), 500);
    } catch (err) {
      clearInterval(interval);
      setInstallError(`BepInEx installation failed: ${err}`);
      setInstallProgress(0);
    } finally {
      setInstalling(false);
    }
  };

  // Step 3: Done
  const handleFinish = async () => {
    try {
      const status = await getGameStatus();
      setGameStatus(status);
    } catch {
      // ok
    }
    setInitialized(true);
  };

  const handleRetryDetect = async () => {
    setDetecting(true);
    setDetectError(null);
    try {
      const status = await detectGame();
      setGameStatus(status);
      setGamePath(status.game_path);
      if (status.installed && status.bepinex_installed) {
        setStep("ready");
      } else if (status.installed) {
        setStep("bepinex");
      }
    } catch (err) {
      setDetectError(`Detection failed: ${err}`);
    } finally {
      setDetecting(false);
    }
  };

  const at = steps.indexOf(step);

  return (
    <div className="flex h-full w-full">
      <div className="wall flex w-[min(30rem,56%)] shrink-0 flex-col overflow-y-auto px-9 pt-5 pb-4">
        <h1 className="font-carved text-[58px] leading-none">Macheim</h1>
        <p className="mt-2 font-display text-[17px] leading-none text-[var(--color-accent-primary)]">Valheim Mod Manager for macOS</p>

        <div className="pegs" role="img" aria-label={`Step ${at + 1} of ${steps.length}`}>
          {steps.map((s, i) => <i key={s} data-state={i < at ? "done" : i === at ? "now" : undefined} />)}
        </div>

        <div className="space-y-3 text-[15px] leading-normal text-[var(--color-text-secondary)]">
          {step === "detect" && (detecting ? (
            <>
              <h2 className="setup-title">Detecting Valheim...</h2>
              <p className="flex items-center gap-2"><Loader2 size={17} className="animate-spin" /> Searching for your Valheim installation</p>
            </>
          ) : detectError ? (
            <>
              <h2 className="setup-title">Valheim Not Found</h2>
              <p role="alert" className="break-words">{detectError}</p>
              <button onClick={handleRetryDetect} className="plank"><Search size={16} /> Retry Detection</button>
            </>
          ) : (
            <>
              <h2 className="setup-title">Valheim Found!</h2>
              <p className="code">{gamePath}</p>
              <button onClick={() => setStep("bepinex")} className="plank">Continue <ArrowRight size={16} /></button>
            </>
          ))}

          {step === "bepinex" && (installing ? (
            <>
              <h2 className="setup-title">Installing BepInEx...</h2>
              <p>Setting up the mod loader framework</p>
              <ProgressBar value={installProgress} label="Progress" />
            </>
          ) : installError ? (
            <>
              <h2 className="setup-title">Installation Failed</h2>
              <p role="alert" className="break-words">{installError}</p>
              <button onClick={handleInstallBepinex} className="plank">Retry Installation</button>
            </>
          ) : (
            <>
              <h2 className="setup-title">Install BepInEx</h2>
              <p>BepInEx is the mod loading framework required for Valheim mods. It needs to be installed once.</p>
              <p className="note flex gap-2 text-[13px]">
                <AlertTriangle size={16} className="mt-0.5 shrink-0 text-[var(--color-warning)]" />
                <span>
                  <strong>macOS Gatekeeper:</strong> After installation, you may need to allow BepInEx
                  libraries in System Preferences &gt; Privacy & Security if prompted.
                </span>
              </p>
              <button onClick={handleInstallBepinex} className="plank">Install BepInEx <ArrowRight size={16} /></button>
            </>
          ))}

          {step === "ready" && (
            <>
              <h2 className="setup-title">You&rsquo;re All Set!</h2>
              <p>Valheim and BepInEx are ready. Start browsing and installing mods.</p>
              <button onClick={handleFinish} className="plank">Start Managing Mods <ArrowRight size={16} /></button>
            </>
          )}
        </div>

        {!detecting && !installing && step !== "ready" && <div className="mt-3 pt-1 border-t border-[#5a432d]"><GameLocationPicker onSelected={status => {
          setGameStatus(status); setGamePath(status.game_path); setDetectError(null); setInstallError(null);
          setStep(status.bepinex_installed ? "ready" : "bepinex");
        }} /></div>}

        <p className="mt-auto pt-3 text-xs text-[var(--color-text-muted)]">Built for macOS &middot; Macheim v1.6.0</p>
      </div>

      <div className="camp flex-1"><Camp asleep={step !== "ready"} /></div>
    </div>
  );
}
