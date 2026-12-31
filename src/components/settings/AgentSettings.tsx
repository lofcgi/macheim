import { useEffect, useState } from "react";
import { Bot, Check, Copy } from "lucide-react";
import { getAgentSetup, installAgentSkill, type Agent, type AgentSetup } from "../../lib/tauri";
import { useAppStore } from "../../store/appStore";

const agents: { id: Agent; name: string }[] = [{ id: "claude", name: "Claude Code" }, { id: "codex", name: "Codex" }];
const PROMPT = "Use the macheim skill. Find three good quality-of-life mods for Valheim, tell me what each one does, and install the ones I pick in a new profile.";
const PROMPTS_URL = "https://github.com/lofcgi/macheim/tree/main/prompts";
const button = "text-xs px-3 py-1.5 rounded-md border border-[var(--color-border-default)] text-[var(--color-text-secondary)] hover:bg-[var(--color-bg-elevated)] disabled:opacity-60 disabled:cursor-default transition-colors cursor-pointer whitespace-nowrap flex items-center gap-1.5";

function CopyRow({ label, text }: { label: string; text: string }) {
  const [copied, setCopied] = useState(false);
  const addToast = useAppStore((s) => s.addToast);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch (err) {
      addToast({ type: "error", message: `Could not copy: ${err}` });
    }
  };
  return (
    <div>
      <p className="mb-1 text-[var(--color-text-secondary)]">{label}</p>
      <div className="flex items-start gap-2">
        <p className="flex-1 min-w-0 break-words select-text font-mono text-xs bg-[var(--color-bg-input)] px-3 py-2 rounded-md">{text}</p>
        <button className={button} onClick={() => void copy()} aria-label={`Copy: ${label}`}>
          {copied ? <Check size={13} /> : <Copy size={13} />}{copied ? "Copied" : "Copy"}
        </button>
      </div>
    </div>
  );
}

export default function AgentSettings() {
  const [setup, setSetup] = useState<AgentSetup | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = () => getAgentSetup().then(setSetup).catch(() => setSetup(null));
  useEffect(() => void refresh(), []);

  const add = async (agent: Agent) => {
    setError(null);
    try {
      await installAgentSkill(agent);
      await refresh();
    } catch (err) {
      setError(String(err));
    }
  };

  if (!setup) return null;
  return (
    <section className="rounded-lg border border-[var(--color-border-default)] bg-[var(--color-bg-card)] p-5 space-y-4 text-sm">
      <h3 className="text-base font-semibold flex items-center gap-2"><Bot size={18} /> AI agents and command line</h3>
      <p className="text-[var(--color-text-secondary)]">
        An AI agent on this Mac can find, install and fix mods for you with the command line tool inside this app. It shows
        every change before making it, and changes can be taken back.
      </p>
      <div className="flex flex-wrap gap-2">
        {agents.map(({ id, name }) => (
          <button key={id} className={button} disabled={setup[id]} onClick={() => void add(id)}>
            {setup[id] && <Check size={13} />}{setup[id] ? `${name} knows Macheim` : `Add to ${name}`}
          </button>
        ))}
      </div>
      {error && <p role="alert" className="text-[var(--color-error)] break-words">{error}</p>}
      <CopyRow label="Then start a new session there and paste this, or ask in your own words:" text={PROMPT} />
      <CopyRow label="The tool, for Terminal and other agents:" text={`"${setup.command}" --help`} />
      <p className="text-xs text-[var(--color-text-muted)]">More prompts, and how to share yours: <span className="select-text">{PROMPTS_URL}</span></p>
    </section>
  );
}
