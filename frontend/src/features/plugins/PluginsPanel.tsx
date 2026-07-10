const plugins = [
  { name: 'workspace-sync', status: 'Enabled', scope: 'File automation' },
  { name: 'memory-indexer', status: 'Paused', scope: 'Memory ingestion' },
  { name: 'terminal-tools', status: 'Enabled', scope: 'CLI actions' },
] as const;

export function PluginsPanel() {
  return (
    <div className="feature-layout">
      <section className="feature-card">
        <p className="eyebrow">Plugins</p>
        <h3>Installed extensions</h3>
        <div className="item-list">
          {plugins.map((plugin) => (
            <article key={plugin.name} className="item-row">
              <div>
                <strong>{plugin.name}</strong>
                <p>{plugin.scope}</p>
              </div>
              <span className="status-chip">{plugin.status}</span>
            </article>
          ))}
        </div>
      </section>

      <section className="feature-grid feature-grid--two">
        <article className="feature-card">
          <p className="eyebrow">Manifest Model</p>
          <h3>Plugin folder contract</h3>
          <p>
            Each plugin should live under <code>plugins/</code> with a manifest, backend hooks, and
            optional frontend surfaces registered through API metadata.
          </p>
        </article>
        <article className="feature-card">
          <p className="eyebrow">Security</p>
          <h3>Backend gatekeeping</h3>
          <p>
            Plugin execution should be validated in the backend so the browser only presents enable,
            disable, inspect, and configure actions.
          </p>
        </article>
      </section>
    </div>
  );
}
