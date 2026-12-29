import { useMemo, useState } from 'react';

import { Poster } from '../components/Preview';
import { SAMPLES, type SampleCategory, type SampleMeta } from '../lib/samples';
import { useVela } from '../store';

const CATEGORIES: SampleCategory[] = ['All', 'Web', 'WebGL', 'Minimal', 'Nature', 'Particles', 'Clock'];

function openInLibrary(sample: SampleMeta): void {
  const store = useVela.getState();
  const exists = store.wallpapers.some((w) => w.id === sample.id);
  if (exists) {
    store.select(sample.id);
    store.setRoute('library');
  } else {
    store.pushToast('info', `${sample.title} is not in your library. Import files to add packs like it.`);
  }
}

function PackCard({ sample }: { sample: SampleMeta }) {
  return (
    <article className="pack-card">
      <div className="pack-cover">
        <Poster id={sample.id} />
        <div className="cover-badges">
          <span className="badge">{sample.badge}</span>
        </div>
      </div>
      <div className="pack-body">
        <div className="field-row">
          <h3 className="section-title">{sample.title}</h3>
        </div>
        <span className="card-facts">
          {sample.badge} · {sample.license}
        </span>
        <p>{sample.blurb}</p>
        <div style={{ marginTop: 4 }}>
          <button type="button" className="btn small" onClick={() => openInLibrary(sample)}>
            Open in Library
          </button>
        </div>
      </div>
    </article>
  );
}

export function ExploreScreen() {
  const [category, setCategory] = useState<SampleCategory>('All');

  const featured = SAMPLES.find((s) => s.featured) ?? SAMPLES[0];
  const side = useMemo(
    () => SAMPLES.filter((s) => s.id !== featured.id && s.category !== 'WebGL').slice(0, 2),
    [featured.id],
  );
  const filtered = useMemo(
    () => SAMPLES.filter((s) => category === 'All' || s.category === category),
    [category],
  );

  return (
    <div className="workspace single">
      <main className="main" aria-label="Explore">
        <div className="screen-head">
          <div>
            <h1 className="page-title">Explore</h1>
            <p className="page-sub">{SAMPLES.length} packs included · no download, no account</p>
          </div>
          <span className="pill">
            <span className="dot" style={{ width: 6, height: 6 }} aria-hidden="true" />
            All local · CC0
          </span>
        </div>

        <div className="feature-grid">
          <article className="feature-card">
            <Poster id={featured.id} />
            <span className="badge solid" style={{ alignSelf: 'flex-start' }}>
              Wallpaper of the week
            </span>
            <h2>{featured.title}</h2>
            <p>
              {featured.blurb} {featured.badge} · {featured.properties.length} properties · {featured.license}
            </p>
            <div style={{ marginTop: 8 }}>
              <button type="button" className="btn primary" onClick={() => openInLibrary(featured)}>
                Open in Library
              </button>
            </div>
          </article>
          <div className="feature-side">
            {side.map((sample) => (
              <article key={sample.id} className="feature-card" style={{ minHeight: 132, padding: 16 }}>
                <Poster id={sample.id} />
                <h2 style={{ fontSize: 18, lineHeight: 22 }}>{sample.title}</h2>
                <p style={{ fontSize: 12 }}>
                  {sample.badge} · {sample.license}
                </p>
                <div style={{ marginTop: 4 }}>
                  <button type="button" className="btn small" onClick={() => openInLibrary(sample)}>
                    Open in Library
                  </button>
                </div>
              </article>
            ))}
          </div>
        </div>

        <div className="lib-header" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12, flexWrap: 'wrap' }}>
          <div className="section-title">All included packs</div>
          <div className="chip-row" role="group" aria-label="Filter packs">
            {CATEGORIES.map((option) => (
              <button
                key={option}
                type="button"
                className={`chip${category === option ? ' active' : ''}`}
                aria-pressed={category === option}
                onClick={() => setCategory(option)}
              >
                {option}
              </button>
            ))}
          </div>
        </div>

        <div className="pack-grid">
          {filtered.map((sample) => (
            <PackCard key={sample.id} sample={sample} />
          ))}
        </div>
        <p className="page-sub" style={{ fontSize: 12 }}>
          Every pack here was made for Vela and released as CC0. No third-party files, music or trademarks are
          included.
        </p>
      </main>
    </div>
  );
}
