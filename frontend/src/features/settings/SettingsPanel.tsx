const settingsGroups = [
  {
    title: 'Startup',
    items: ['Launch browser after backend health check', 'Prefer Rust launcher path', 'Keep legacy Python bootstrap as fallback'],
  },
  {
    title: 'Interface',
    items: ['Premium dark theme', 'Dense workspace layout', 'Module-first navigation'],
  },
  {
    title: 'Runtime',
    items: ['Backend owns inference', 'llama.cpp integration path reserved', 'SQLite persistence planned'],
  },
] as const;

export function SettingsPanel() {
  return (
    <div className="feature-layout">
      <section className="feature-grid feature-grid--three">
        {settingsGroups.map((group) => (
          <article key={group.title} className="feature-card">
            <p className="eyebrow">{group.title}</p>
            <h3>{group.title} controls</h3>
            <div className="setting-list">
              {group.items.map((item) => (
                <label key={item} className="setting-item">
                  <input type="checkbox" defaultChecked />
                  <span>{item}</span>
                </label>
              ))}
            </div>
          </article>
        ))}
      </section>

      <section className="feature-card">
        <p className="eyebrow">Runtime Paths</p>
        <h3>Core RIGEL — MK-I directories</h3>
        <div className="path-grid">
          <code>runtime/python</code>
          <code>runtime/llama.cpp</code>
          <code>models/</code>
          <code>workspace/</code>
          <code>plugins/</code>
          <code>logs/</code>
        </div>
      </section>
    </div>
  );
}
