const logLines = [
  '[launcher] verifying runtime folders',
  '[launcher] selected python runtime: venv/bin/python',
  '[backend] starting uvicorn backend.main:app',
  '[backend] health check passed',
  '[ui] browser session ready',
] as const;

export function TerminalPanel() {
  return (
    <div className="feature-layout">
      <section className="feature-card terminal-card">
        <p className="eyebrow">Terminal</p>
        <h3>Operations stream</h3>
        <div className="terminal-output">
          {logLines.map((line) => (
            <div key={line} className="terminal-line">
              <span>$</span>
              <code>{line}</code>
            </div>
          ))}
        </div>
      </section>

      <section className="feature-card">
        <p className="eyebrow">Command Routing</p>
        <h3>Tool execution model</h3>
        <p>
          The UI should display process output and command history, but real command execution should
          stay in the launcher or backend process layer.
        </p>
      </section>
    </div>
  );
}
