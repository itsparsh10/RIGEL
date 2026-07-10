const systemCards = [
  {
    label: 'Launcher',
    value: 'Rust Native',
    copy: 'Configured as the primary startup path for RIGEL — MK-I with backend orchestration and process monitoring.',
  },
  {
    label: 'Backend',
    value: 'FastAPI',
    copy: 'Owns inference orchestration, runtime coordination, and system APIs instead of the browser.',
  },
  {
    label: 'UI Runtime',
    value: 'React + Vite',
    copy: 'Focused on product surfaces like chat, settings, files, plugins, terminal, and memory.',
  },
  {
    label: 'Storage',
    value: 'SQLite Ready',
    copy: 'The repo layout is prepared for a persistent local data layer and memory tooling.',
  },
] as const;

const launchSteps = [
  'Double click RIGEL launcher',
  'Rust launcher verifies runtime and config',
  'Launcher selects Python and model runtime',
  'FastAPI starts and reports healthy',
  'Browser opens the built React UI',
  'Launcher keeps monitoring the backend',
];

export function OverviewPanel() {
  return (
    <div className="feature-layout">
      <section className="feature-grid feature-grid--two">
        {systemCards.map((card) => (
          <article key={card.label} className="feature-card">
            <p className="eyebrow">{card.label}</p>
            <h3>{card.value}</h3>
            <p>{card.copy}</p>
          </article>
        ))}
      </section>

      <section className="feature-card">
        <p className="eyebrow">Startup Flow</p>
        <h3>RIGEL — MK-I boot sequence</h3>
        <div className="step-list">
          {launchSteps.map((step, index) => (
            <div key={step} className="step-item">
              <span className="step-index">{index + 1}</span>
              <p>{step}</p>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
