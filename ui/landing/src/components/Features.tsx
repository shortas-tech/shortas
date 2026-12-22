import React, { useState } from 'react';
import './Features.css';
import {
  ActivityIcon,
  BarChartIcon,
  CheckIcon,
  GitBranchIcon,
  GlobeIcon,
  QrCodeIcon,
  SlidersIcon,
} from './Icons';

type ShowcaseTabId = 'routing' | 'analytics' | 'qr' | 'clickstream';

interface ShowcaseTab {
  id: ShowcaseTabId;
  label: string;
  title: string;
  description: string;
  bullets: string[];
  icon: React.ReactNode;
}

const SHOWCASE_TABS: ShowcaseTab[] = [
  {
    id: 'routing',
    label: 'Conditional routing',
    title: 'One short link, tailored to every visitor',
    description:
      'Stack priority-ordered rules to send visitors to the right page based on OS, device, browser, country, language, schedule, or a random percentage split.',
    bullets: [
      'Match by OS, device, browser, country, language, date, or random %',
      'Compare clicks and conversion rates across every branch',
      'Pick exact 301, 302, 307, or 308 redirect status codes',
    ],
    icon: <GitBranchIcon width={17} height={17} />,
  },
  {
    id: 'analytics',
    label: 'Click analytics',
    title: 'Real visitors, clean sources, and local-time patterns',
    description:
      'Separate raw clicks from 30-minute sessions and distinct visitors, filter out bots, and see exactly which apps and hours drive engagement.',
    bullets: [
      'Clicks, sessions, distinct visitors, and human vs. bot split',
      'In-app browser detection for Instagram, TikTok, LinkedIn, X, and more',
      'Weekday × hour activity heatmap, world map, and side-by-side route comparison',
    ],
    icon: <BarChartIcon width={17} height={17} />,
  },
  {
    id: 'qr',
    label: 'QR designer',
    title: 'Branded SVG QR codes saved to every route',
    description:
      'Style QR codes directly inside the dashboard without leaving your link workflow—ready for print packaging, slides, and event signage.',
    bullets: [
      'Six dot styles including rounded, dots, and classy patterns',
      'Custom foreground and background colors with live preview',
      'Upload a center logo with automatic high error correction and SVG download',
    ],
    icon: <QrCodeIcon width={17} height={17} />,
  },
  {
    id: 'clickstream',
    label: 'Live clickstream',
    title: 'Watch clicks land in real time',
    description:
      'Inspect every click as it happens—auto-refreshing every 5 seconds with instant search, device and country filters, and one-click pause.',
    bullets: [
      'Auto-refreshes every 5 seconds or pauses while you inspect',
      'Shows route, destination, city, device model, browser, OS, and IP',
      'Flags bots and distinguishes new vs. returning sessions at a glance',
    ],
    icon: <ActivityIcon width={17} height={17} />,
  },
];

/* --- Interactive Routing Preview Data --- */
interface VisitorPreset {
  id: string;
  label: string;
  meta: string;
  matchedRuleId: string;
  resolvedUrl: string;
}

const VISITOR_PRESETS: VisitorPreset[] = [
  {
    id: 'ios-us',
    label: 'iPhone · US',
    meta: 'OS: iOS · Country: US',
    matchedRuleId: 'rule-ios',
    resolvedUrl: 'https://apps.apple.com/app/yourbrand',
  },
  {
    id: 'desktop-de',
    label: 'Desktop · DE',
    meta: 'OS: macOS · Country: DE',
    matchedRuleId: 'rule-de',
    resolvedUrl: 'https://shop.yourbrand.com/de',
  },
  {
    id: 'split-b',
    label: 'A/B test (20%)',
    meta: 'Random %: 88 (> 80)',
    matchedRuleId: 'rule-split',
    resolvedUrl: 'https://yourbrand.com/pricing-b',
  },
  {
    id: 'fallback',
    label: 'Other visitor',
    meta: 'OS: Windows · Country: UK',
    matchedRuleId: 'rule-default',
    resolvedUrl: 'https://yourbrand.com/app',
  },
];

const ROUTING_RULES = [
  { id: 'rule-ios', condition: 'OS is iOS', dest: 'apps.apple.com/app/yourbrand' },
  { id: 'rule-de', condition: 'Country is DE', dest: 'shop.yourbrand.com/de' },
  { id: 'rule-split', condition: 'Random % > 80', dest: 'yourbrand.com/pricing-b' },
  { id: 'rule-default', condition: 'Default destination', dest: 'yourbrand.com/app' },
];

/* --- Interactive Analytics Preview Data --- */
const TRAFFIC_SOURCES = [
  { name: 'Instagram', note: 'in-app browser', clicks: 1840, share: 42 },
  { name: 'LinkedIn', note: 'in-app browser', clicks: 960, share: 22 },
  { name: 'newsletter.example', clicks: 790, share: 18 },
  { name: 'Direct / unknown', clicks: 780, share: 18 },
];

const HEATMAP_DAYS = [
  { day: 'Mon', cells: [0.1, 0.25, 0.6, 0.85, 0.7, 0.45, 0.2, 0.1] },
  { day: 'Tue', cells: [0.1, 0.35, 0.75, 1.0, 0.8, 0.55, 0.25, 0.15] },
  { day: 'Wed', cells: [0.15, 0.3, 0.7, 0.9, 0.85, 0.5, 0.25, 0.1] },
  { day: 'Thu', cells: [0.1, 0.4, 0.8, 0.95, 0.75, 0.6, 0.3, 0.15] },
  { day: 'Fri', cells: [0.1, 0.25, 0.55, 0.7, 0.55, 0.35, 0.2, 0.1] },
];

const TOP_COUNTRIES = [
  { name: 'United States', clicks: '2,140', pct: 49 },
  { name: 'Germany', clicks: '920', pct: 21 },
  { name: 'United Kingdom', clicks: '610', pct: 14 },
  { name: 'France', clicks: '390', pct: 9 },
];

/* --- Interactive QR Designer Preview Data --- */
type QrDotStyle = 'square' | 'rounded' | 'dots';

const QR_COLORS = [
  { hex: '#0f172a', label: 'Ink navy' },
  { hex: '#2563eb', label: 'Cobalt blue' },
  { hex: '#059669', label: 'Emerald' },
  { hex: '#7c3aed', label: 'Violet' },
];

const QR_MATRIX: number[][] = [
  [1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1, 1],
  [1, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 0, 1],
  [1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1],
  [1, 0, 0, 0, 1, 0, 1, 1, 1, 0, 0, 0, 1],
  [1, 1, 1, 1, 1, 0, 0, 1, 1, 1, 1, 1, 1],
  [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0],
  [1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 0, 1],
  [0, 1, 0, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0],
  [1, 1, 1, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1],
  [1, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0],
  [1, 0, 1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 1],
  [1, 0, 0, 0, 1, 0, 1, 1, 0, 0, 1, 0, 1],
  [1, 1, 1, 1, 1, 0, 0, 1, 1, 0, 1, 1, 1],
];

/* --- Interactive Clickstream Preview Data --- */
interface StreamEvent {
  id: string;
  time: string;
  route: string;
  location: string;
  device: string;
  browser: string;
  session: 'new' | 'returning';
  isBot: boolean;
}

const STREAM_EVENTS: StreamEvent[] = [
  {
    id: 'e1',
    time: '2s ago',
    route: '/spring-sale',
    location: 'Berlin, DE',
    device: 'Mobile · iPhone',
    browser: 'Safari · iOS 18',
    session: 'new',
    isBot: false,
  },
  {
    id: 'e2',
    time: '9s ago',
    route: '/app',
    location: 'Austin, US',
    device: 'Desktop',
    browser: 'Chrome · macOS',
    session: 'returning',
    isBot: false,
  },
  {
    id: 'e3',
    time: '18s ago',
    route: '/pricing',
    location: 'Dublin, IE',
    device: 'Bot',
    browser: 'Googlebot · Linux',
    session: 'new',
    isBot: true,
  },
  {
    id: 'e4',
    time: '31s ago',
    route: '/newsletter',
    location: 'London, UK',
    device: 'Mobile · Pixel 9',
    browser: 'Instagram · Android',
    session: 'new',
    isBot: false,
  },
];

/* --- Six Core Capability Cards (derived directly from ../dashboard) --- */
const CAPABILITIES = [
  {
    icon: <GitBranchIcon width={20} height={20} />,
    tone: 'primary',
    title: 'Conditional routing & A/B splits',
    description:
      'Route one link by country, OS, device, browser, language, schedule, or random % split—and compare each branch’s performance.',
  },
  {
    icon: <BarChartIcon width={20} height={20} />,
    tone: 'accent',
    title: 'Human vs. bot analytics',
    description:
      'Track clicks, 30-minute sessions, and distinct visitors separately, with in-app browser attribution, heatmaps, world maps, and route comparisons.',
  },
  {
    icon: <ActivityIcon width={20} height={20} />,
    tone: 'emerald',
    title: 'Real-time clickstream',
    description:
      'Watch clicks arrive every 5 seconds with pause/resume, instant search, and filters by device, country, or route.',
  },
  {
    icon: <QrCodeIcon width={20} height={20} />,
    tone: 'amber',
    title: 'Branded SVG QR codes',
    description:
      'Customize dot styles, brand colors, size, and center logos for every route, with automatic high error correction and crisp SVG downloads.',
  },
  {
    icon: <SlidersIcon width={20} height={20} />,
    tone: 'primary',
    title: 'Custom social previews & HTTP codes',
    description:
      'Set custom OpenGraph titles, descriptions, and preview images for Slack, WhatsApp, and X; tag links and pick 301, 302, 307, or 308 redirects.',
  },
  {
    icon: <GlobeIcon width={20} height={20} />,
    tone: 'emerald',
    title: 'Custom domains & fallback pages',
    description:
      'Verify your own domains with guided TXT and CNAME records, configure custom index and 404 pages, and spot DNS or blocked-route issues fast.',
  },
];

const Features: React.FC = () => {
  const [activeTab, setActiveTab] = useState<ShowcaseTabId>('routing');

  // Interactive preview states
  const [visitorId, setVisitorId] = useState<string>(VISITOR_PRESETS[0].id);
  const [analyticsView, setAnalyticsView] = useState<'insights' | 'metrics'>('insights');
  const [qrDotStyle, setQrDotStyle] = useState<QrDotStyle>('rounded');
  const [qrColor, setQrColor] = useState<string>(QR_COLORS[1].hex);
  const [qrHasLogo, setQrHasLogo] = useState<boolean>(true);
  const [streamFilter, setStreamFilter] = useState<'all' | 'human' | 'bot'>('all');
  const [streamLive, setStreamLive] = useState<boolean>(true);

  const currentTab = SHOWCASE_TABS.find((t) => t.id === activeTab) || SHOWCASE_TABS[0];
  const activeVisitor = VISITOR_PRESETS.find((v) => v.id === visitorId) || VISITOR_PRESETS[0];

  const visibleEvents = STREAM_EVENTS.filter((ev) => {
    if (streamFilter === 'human') return !ev.isBot;
    if (streamFilter === 'bot') return ev.isBot;
    return true;
  });

  const isCenterLogoCell = (row: number, col: number) =>
    qrHasLogo && row >= 5 && row <= 7 && col >= 5 && col <= 7;

  return (
    <section id="features" className="features section" aria-labelledby="features-heading">
      <div className="container">
        <span className="section-eyebrow">Features</span>
        <h2 id="features-heading" className="section-title">Everything inside your link dashboard</h2>
        <p className="section-subtitle">
          Smart routing, human-first analytics, branded QR codes, live clickstream and custom link previews—built to work together out of the box.
        </p>

        {/* Interactive Capability Stage */}
        <div className="features-stage">
          <div className="features-tabs" role="tablist" aria-label="Dashboard capabilities">
            {SHOWCASE_TABS.map((tab) => {
              const isSelected = tab.id === activeTab;
              return (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={isSelected}
                  className={`features-tab${isSelected ? ' is-active' : ''}`}
                  onClick={() => setActiveTab(tab.id)}
                >
                  <span className="features-tab-icon" aria-hidden="true">
                    {tab.icon}
                  </span>
                  <span>{tab.label}</span>
                </button>
              );
            })}
          </div>

          <div
            key={currentTab.id}
            className="features-stage-body"
            role="tabpanel"
            aria-label={currentTab.label}
          >
            <div className="features-stage-copy">
              <h3>{currentTab.title}</h3>
              <p>{currentTab.description}</p>
              <ul className="features-bullets">
                {currentTab.bullets.map((bullet) => (
                  <li key={bullet}>
                    <span className="features-bullet-icon" aria-hidden="true">
                      <CheckIcon width={14} height={14} />
                    </span>
                    <span>{bullet}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="features-stage-preview">
              {/* TAB 1: Conditional Routing */}
              {activeTab === 'routing' && (
                <figure className="fp-card" aria-label="Interactive conditional routing example">
                  <figcaption className="fp-header">
                    <span className="fp-title">
                      <code>go.yourbrand.com/app</code>
                    </span>
                    <span className="example-label">Example</span>
                  </figcaption>

                  <div className="fp-controls-row">
                    <span className="fp-controls-label">Simulate visitor</span>
                    <div className="fp-pills" role="group" aria-label="Simulate visitor context">
                      {VISITOR_PRESETS.map((preset) => (
                        <button
                          key={preset.id}
                          type="button"
                          className={`fp-pill${preset.id === activeVisitor.id ? ' is-active' : ''}`}
                          aria-pressed={preset.id === activeVisitor.id}
                          onClick={() => setVisitorId(preset.id)}
                        >
                          {preset.label}
                        </button>
                      ))}
                    </div>
                  </div>

                  <ol className="fp-rules">
                    {ROUTING_RULES.map((rule, idx) => {
                      const isMatch = rule.id === activeVisitor.matchedRuleId;
                      return (
                        <li
                          key={rule.id}
                          className={`fp-rule${isMatch ? ' is-matched' : ''}`}
                        >
                          <span className="fp-rule-order">
                            {idx < ROUTING_RULES.length - 1 ? idx + 1 : '∗'}
                          </span>
                          <div className="fp-rule-text">
                            <span className="fp-rule-cond">{rule.condition}</span>
                            <span className="fp-rule-dest">→ {rule.dest}</span>
                          </div>
                          {isMatch && <span className="fp-match-badge">Matched</span>}
                        </li>
                      );
                    })}
                  </ol>

                  <div className="fp-result" aria-live="polite">
                    <span className="fp-http-code">302</span>
                    <code className="fp-result-url">{activeVisitor.resolvedUrl}</code>
                  </div>
                </figure>
              )}

              {/* TAB 2: Click Analytics */}
              {activeTab === 'analytics' && (
                <figure className="fp-card" aria-label="Interactive analytics example">
                  <figcaption className="fp-header">
                    <div className="fp-pills" role="group" aria-label="Switch analytics view">
                      <button
                        type="button"
                        className={`fp-pill${analyticsView === 'insights' ? ' is-active' : ''}`}
                        aria-pressed={analyticsView === 'insights'}
                        onClick={() => setAnalyticsView('insights')}
                      >
                        Sources &amp; Heatmap
                      </button>
                      <button
                        type="button"
                        className={`fp-pill${analyticsView === 'metrics' ? ' is-active' : ''}`}
                        aria-pressed={analyticsView === 'metrics'}
                        onClick={() => setAnalyticsView('metrics')}
                      >
                        Human vs. Bot
                      </button>
                    </div>
                    <span className="example-label">Example</span>
                  </figcaption>

                  {analyticsView === 'insights' ? (
                    <div className="fp-analytics-stack">
                      <div>
                        <p className="fp-subhead">Traffic sources</p>
                        <ul className="fp-bars tabular">
                          {TRAFFIC_SOURCES.map((src) => (
                            <li key={src.name} className="fp-bar-row">
                              <span className="fp-bar-name">
                                {src.name}
                                {src.note && <span className="fp-bar-note"> · {src.note}</span>}
                              </span>
                              <span className="fp-bar-track" aria-hidden="true">
                                <span className="fp-bar-fill" style={{ width: `${src.share * 2}%` }} />
                              </span>
                              <span className="fp-bar-val">{src.share}%</span>
                            </li>
                          ))}
                        </ul>
                      </div>

                      <div>
                        <p className="fp-subhead">Activity by weekday &amp; hour (local time)</p>
                        <div className="fp-heatmap" aria-hidden="true">
                          {HEATMAP_DAYS.map((row) => (
                            <div key={row.day} className="fp-heatmap-row">
                              <span className="fp-heatmap-day">{row.day}</span>
                              {row.cells.map((intensity, idx) => (
                                <span
                                  key={idx}
                                  className="fp-heatmap-cell"
                                  style={{ opacity: intensity }}
                                />
                              ))}
                            </div>
                          ))}
                        </div>
                      </div>
                    </div>
                  ) : (
                    <div className="fp-analytics-stack">
                      <dl className="fp-kpi-grid tabular">
                        <div className="fp-kpi">
                          <dt>Clicks</dt>
                          <dd>4,370</dd>
                        </div>
                        <div className="fp-kpi">
                          <dt>Sessions</dt>
                          <dd>3,810</dd>
                        </div>
                        <div className="fp-kpi">
                          <dt>Visitors</dt>
                          <dd>3,240</dd>
                        </div>
                        <div className="fp-kpi fp-kpi-good">
                          <dt>Human</dt>
                          <dd>94%</dd>
                        </div>
                      </dl>

                      <div>
                        <p className="fp-subhead">Top countries</p>
                        <ul className="fp-bars tabular">
                          {TOP_COUNTRIES.map((c) => (
                            <li key={c.name} className="fp-bar-row">
                              <span className="fp-bar-name">{c.name}</span>
                              <span className="fp-bar-track" aria-hidden="true">
                                <span className="fp-bar-fill" style={{ width: `${c.pct * 1.8}%` }} />
                              </span>
                              <span className="fp-bar-val">{c.clicks}</span>
                            </li>
                          ))}
                        </ul>
                      </div>
                    </div>
                  )}
                </figure>
              )}

              {/* TAB 3: QR Code Designer */}
              {activeTab === 'qr' && (
                <figure className="fp-card" aria-label="Interactive QR designer example">
                  <figcaption className="fp-header">
                    <span className="fp-title">QR Code Designer</span>
                    <span className="example-label">Example</span>
                  </figcaption>

                  <div className="fp-qr-layout">
                    <div className="fp-qr-controls">
                      <div>
                        <span className="fp-subhead">Dot style</span>
                        <div className="fp-pills" role="group" aria-label="QR dot style">
                          {(['square', 'rounded', 'dots'] as QrDotStyle[]).map((style) => (
                            <button
                              key={style}
                              type="button"
                              className={`fp-pill${qrDotStyle === style ? ' is-active' : ''}`}
                              aria-pressed={qrDotStyle === style}
                              onClick={() => setQrDotStyle(style)}
                            >
                              {style.charAt(0).toUpperCase() + style.slice(1)}
                            </button>
                          ))}
                        </div>
                      </div>

                      <div>
                        <span className="fp-subhead">Foreground color</span>
                        <div className="fp-swatches" role="group" aria-label="QR foreground color">
                          {QR_COLORS.map((swatch) => (
                            <button
                              key={swatch.hex}
                              type="button"
                              className={`fp-swatch${qrColor === swatch.hex ? ' is-active' : ''}`}
                              style={{ backgroundColor: swatch.hex }}
                              aria-label={swatch.label}
                              aria-pressed={qrColor === swatch.hex}
                              onClick={() => setQrColor(swatch.hex)}
                            />
                          ))}
                        </div>
                      </div>

                      <div className="fp-qr-toggle-row">
                        <button
                          type="button"
                          className={`fp-pill${qrHasLogo ? ' is-active' : ''}`}
                          aria-pressed={qrHasLogo}
                          onClick={() => setQrHasLogo((v) => !v)}
                        >
                          {qrHasLogo ? 'Center logo: On' : 'Center logo: Off'}
                        </button>
                        <span className="fp-qr-ecc">ECC {qrHasLogo ? 'H' : 'M'} · SVG</span>
                      </div>
                    </div>

                    <div className="fp-qr-canvas" aria-label={`QR preview in ${qrDotStyle} style`}>
                      <svg viewBox="0 0 130 130" className="fp-qr-svg" role="img" aria-hidden="true">
                        <rect width="130" height="130" rx="8" fill="#ffffff" />
                        {QR_MATRIX.map((row, r) =>
                          row.map((val, c) => {
                            if (!val || isCenterLogoCell(r, c)) return null;
                            const x = c * 10 + 1;
                            const y = r * 10 + 1;
                            if (qrDotStyle === 'dots') {
                              return (
                                <circle
                                  key={`${r}-${c}`}
                                  cx={x + 4}
                                  cy={y + 4}
                                  r={3.8}
                                  fill={qrColor}
                                />
                              );
                            }
                            return (
                              <rect
                                key={`${r}-${c}`}
                                x={x}
                                y={y}
                                width={8}
                                height={8}
                                rx={qrDotStyle === 'rounded' ? 2.6 : 0.4}
                                fill={qrColor}
                              />
                            );
                          })
                        )}
                        {qrHasLogo && (
                          <g>
                            <rect x="49" y="49" width="32" height="32" rx="7" fill="#0f172a" />
                            <path
                              d="M68.5 62.2c-.8-1.2-2.1-1.8-3.6-1.8-2 0-3.5 1-3.5 2.6 0 3.6 7.3 2 7.3 5.9 0 1.7-1.6 2.8-3.8 2.8-1.7 0-3.1-.7-3.8-1.9"
                              fill="none"
                              stroke="#ffffff"
                              strokeWidth="3"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                            />
                            <circle cx="73" cy="70.5" r="2.6" fill="#f59e0b" />
                          </g>
                        )}
                      </svg>
                    </div>
                  </div>
                </figure>
              )}

              {/* TAB 4: Live Clickstream */}
              {activeTab === 'clickstream' && (
                <figure className="fp-card" aria-label="Interactive live clickstream example">
                  <figcaption className="fp-header">
                    <button
                      type="button"
                      className={`fp-live-pill${streamLive ? ' is-live' : ''}`}
                      aria-pressed={streamLive}
                      onClick={() => setStreamLive((v) => !v)}
                    >
                      <span className="fp-live-dot" aria-hidden="true" />
                      {streamLive ? 'Live · 5s' : 'Paused'}
                    </button>
                    <div className="fp-pills" role="group" aria-label="Filter clickstream events">
                      {(['all', 'human', 'bot'] as const).map((kind) => (
                        <button
                          key={kind}
                          type="button"
                          className={`fp-pill${streamFilter === kind ? ' is-active' : ''}`}
                          aria-pressed={streamFilter === kind}
                          onClick={() => setStreamFilter(kind)}
                        >
                          {kind.charAt(0).toUpperCase() + kind.slice(1)}
                        </button>
                      ))}
                    </div>
                  </figcaption>

                  <ul className="fp-stream-list">
                    {visibleEvents.map((ev) => (
                      <li key={ev.id} className={`fp-stream-row${ev.isBot ? ' is-bot' : ''}`}>
                        <span className="fp-stream-time tabular">{ev.time}</span>
                        <div className="fp-stream-main">
                          <div className="fp-stream-top">
                            <code className="fp-stream-route">{ev.route}</code>
                            <span className="fp-stream-loc">{ev.location}</span>
                          </div>
                          <span className="fp-stream-meta">
                            {ev.device} · {ev.browser}
                          </span>
                        </div>
                        <div className="fp-stream-badges">
                          <span className={`fp-badge${ev.session === 'new' ? ' is-green' : ''}`}>
                            {ev.session}
                          </span>
                          {ev.isBot && <span className="fp-badge is-amber">bot</span>}
                        </div>
                      </li>
                    ))}
                  </ul>
                </figure>
              )}
            </div>
          </div>
        </div>

        {/* Complete Capability Grid */}
        <div className="features-grid">
          {CAPABILITIES.map((item) => (
            <article key={item.title} className="feature-card">
              <div className={`feature-icon is-${item.tone}`} aria-hidden="true">
                {item.icon}
              </div>
              <h3>{item.title}</h3>
              <p>{item.description}</p>
            </article>
          ))}
        </div>
      </div>
    </section>
  );
};

export default Features;
