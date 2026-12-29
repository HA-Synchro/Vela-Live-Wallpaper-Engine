import { useState } from 'react';

import { useVela } from '../store';
import { Segmented, Toggle } from './Controls';
import { Poster } from './Preview';

const SAMPLES_PREVIEW_IDS = ['aurora-drift', 'slow-orbit', 'deep-forest', 'paper-kites'];

/**
 * First run: a 60-second setup. One welcome card, one settings card,
 * then into the Library with a sample pack already applied.
 * No account form. Hit targets are 44 px here.
 */
export function Onboarding() {
  const [step, setStep] = useState(0);
  const settings = useVela((s) => s.settings);
  const displays = useVela((s) => s.displays);
  const updateSettings = useVela((s) => s.updateSettings);
  const finishOnboarding = useVela((s) => s.finishOnboarding);

  if (!settings.onboardingDone) {
    // Onboarding is visible when the flag is false.
  }

  return (
    <div className="onboarding" role="dialog" aria-modal="true" aria-label="Welcome to Vela">
      <div className="onboarding-card">
        <div className="onboarding-steps" aria-hidden="true">
          <span className={step >= 0 ? 'on' : ''} />
          <span className={step >= 1 ? 'on' : ''} />
          <span className={step >= 2 ? 'on' : ''} />
        </div>

        {step === 0 ? (
          <>
            <div>
              <div className="brand" style={{ padding: 0, marginBottom: 10 }}>
                <span className="brand-mark" aria-hidden="true">
                  V
                </span>
                Vela
              </div>
              <h1>A living desktop, calm and free.</h1>
            </div>
            <p>
              Vela puts video, GIF, image and interactive web wallpapers behind your desktop icons. No account, no
              subscription, no ads, no telemetry.
            </p>
            <div className="onboarding-preview">
              <Poster id="aurora-drift" />
            </div>
            <div className="onboarding-actions">
              <span />
              <button type="button" className="btn primary large" onClick={() => setStep(1)}>
                Get started
              </button>
            </div>
          </>
        ) : null}

        {step === 1 ? (
          <>
            <h1>Use these settings?</h1>
            <p>They keep laptops cool and quiet. You can change each one later in Settings.</p>
            <div className="onboarding-options">
              <Toggle
                label="Pause on battery power"
                hint="Wallpapers rest while the PC runs on battery."
                checked={settings.pauseOnBattery}
                onChange={(next) => void updateSettings({ pauseOnBattery: next })}
              />
              <Toggle
                label="Pause when a fullscreen app is in front"
                hint="Games, videos and presentations get the whole GPU."
                checked={settings.pauseFullscreen}
                onChange={(next) => void updateSettings({ pauseFullscreen: next })}
              />
              <div className="field-row" style={{ padding: '8px 0' }}>
                <span className="field-label">Frame-rate cap</span>
                <Segmented
                  label="Frame-rate cap"
                  value={settings.fpsCap}
                  options={[
                    { value: 15, label: '15' },
                    { value: 30, label: '30' },
                    { value: 60, label: '60' },
                  ]}
                  onChange={(value) => void updateSettings({ fpsCap: value })}
                />
              </div>
            </div>
            <p style={{ fontSize: 12 }}>30 FPS is the default. It looks smooth and uses about half the power of 60.</p>
            <div className="onboarding-actions">
              <button type="button" className="btn ghost large" onClick={() => setStep(0)}>
                Back
              </button>
              <button type="button" className="btn primary large" onClick={() => setStep(2)}>
                Use these settings
              </button>
            </div>
          </>
        ) : null}

        {step === 2 ? (
          <>
            <h1>Your desktop is ready.</h1>
            <p>
              {displays.length > 0
                ? `We will start with Aurora Drift on ${displays.find((d) => d.primary)?.name ?? displays[0].name}.`
                : 'Vela will show your library first. Connect a display to apply a wallpaper.'}{' '}
              The Library is always one click away, and the tray keeps your wallpapers running when this window is
              closed.
            </p>
            <div className="onboarding-samples" aria-hidden="true" style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 8 }}>
              {SAMPLES_PREVIEW_IDS.map((id) => (
                <div key={id} className="onboarding-preview" style={{ height: 72 }}>
                  <Poster id={id} />
                </div>
              ))}
            </div>
            <p style={{ fontSize: 12 }}>
              8 original sample packs are included. All are CC0 and need no download.
            </p>
            <div className="onboarding-actions">
              <button type="button" className="btn ghost large" onClick={() => setStep(1)}>
                Back
              </button>
              <button type="button" className="btn primary large" onClick={() => void finishOnboarding()}>
                Open my library
              </button>
            </div>
          </>
        ) : null}
      </div>
    </div>
  );
}
