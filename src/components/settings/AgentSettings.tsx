import { useEffect, useState } from "react";
import { Check, Copy } from "lucide-react";
import { getAgentSetup, installAgentSkill, type Agent, type AgentSetup } from "../../lib/tauri";
import { useAppStore } from "../../store/appStore";

const agents: { id: Agent; name: string }[] = [{ id: "claude", name: "Claude Code" }, { id: "codex", name: "Codex" }];
const PROMPT = "Use the macheim skill. Find three good quality-of-life mods for Valheim, tell me what each one does, and install the ones I pick in a new profile.";
const PROMPTS_URL = "https://github.com/lofcgi/macheim/tree/main/prompts";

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
      <p className="mb-1">{label}</p>
      <div className="flex items-start gap-2">
        <p className="code flex-1 min-w-0">{text}</p>
        <button className="plank plank-stone plank-small" onClick={() => void copy()} aria-label={`Copy: ${label}`}>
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
    <section className="setting">
      <h3>AI agents and command line</h3>
      <div className="space-y-4">
        <p>
          An AI agent on this Mac can find, install and fix mods for you with the command line tool inside this app. It shows
          every change before making it, and changes can be taken back.
        </p>
        <div className="flex flex-wrap gap-2">
          {agents.map(({ id, name }) => (
            <button key={id} className="plank plank-stone plank-small" disabled={setup[id]} onClick={() => void add(id)}>
              {setup[id] && <Check size={13} />}{setup[id] ? `${name} knows Macheim` : `Add to ${name}`}
            </button>
          ))}
        </div>
        {error && <p role="alert" className="problem">{error}</p>}
        <CopyRow label="Then start a new session there and paste this, or ask in your own words:" text={PROMPT} />
        <CopyRow label="The tool, for Terminal and other agents:" text={`"${setup.command}" --help`} />
        <p className="small">More prompts, and how to share yours: <span className="select-text break-all">{PROMPTS_URL}</span></p>
      </div>
    </section>
  );
}
