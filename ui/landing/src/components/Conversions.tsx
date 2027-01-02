import React, { useState } from 'react';
import './Conversions.css';
import Address from './Address';
import { ArrowRightIcon } from './Icons';
import SectionHead from './SectionHead';
import { EXTERNAL, getGuideLink } from '../config/links';

const POINTS = [
  {
    title: 'Revenue per link, less refunds',
    text: 'See what each link earned after refunds, next to its conversion rate and average order value.',
  },
  {
    title: 'A funnel from click to sale',
    text: 'Define your own steps, such as signup, trial and purchase, and see where visitors drop off and how long each step takes.',
  },
  {
    title: 'Find what works',
    text: 'Break results down by link, country, device and browser, and compare them with the period before.',
  },
];

interface FunnelSegment {
  id: 'all' | 'desktop' | 'mobile';
  label: string;
  delta: string;
  netRevenue: string;
  refunds: string;
  avgValue: string;
  steps: Array<{
    name: string;
    count: string;
    share: number;
    timing?: string;
  }>;
}

// Made-up figures for the illustration, which is labelled "Example". Each
// share is the step's count divided by the clicks.
const FUNNEL_SEGMENTS: FunnelSegment[] = [
  {
    id: 'all',
    label: 'All traffic',
    delta: '+18% vs previous 30d',
    netRevenue: '€3,038',
    refunds: '€98 refunded',
    avgValue: '€49',
    steps: [
      { name: 'Clicks', count: '1,240', share: 100 },
      { name: 'Added to cart', count: '310', share: 25, timing: '1m 40s median' },
      { name: 'Purchase', count: '62', share: 5, timing: '4m 15s median' },
    ],
  },
  {
    id: 'desktop',
    label: 'Desktop',
    delta: '+24% vs previous 30d',
    netRevenue: '€2,288',
    refunds: '€49 refunded',
    avgValue: '€52',
    steps: [
      { name: 'Clicks', count: '710', share: 100 },
      { name: 'Added to cart', count: '206', share: 29, timing: '1m 18s median' },
      { name: 'Purchase', count: '44', share: 6.2, timing: '3m 50s median' },
    ],
  },
  {
    id: 'mobile',
    label: 'Mobile',
    delta: '+9% vs previous 30d',
    netRevenue: '€750',
    refunds: '€49 refunded',
    avgValue: '€42',
    steps: [
      { name: 'Clicks', count: '530', share: 100 },
      { name: 'Added to cart', count: '104', share: 19.6, timing: '2m 05s median' },
      { name: 'Purchase', count: '18', share: 3.4, timing: '5m 10s median' },
    ],
  },
];

const Conversions: React.FC = () => {
  const [segmentId, setSegmentId] = useState<FunnelSegment['id']>('all');
  const guide = getGuideLink('conversionTracking');
  const activeSegment =
    FUNNEL_SEGMENTS.find((s) => s.id === segmentId) || FUNNEL_SEGMENTS[0];

  return (
    <section id="conversions" className="conversions section section-alt">
      <div className="container">
        <SectionHead eyebrow="Conversion tracking" title="Follow every link from click to sale" pro>
          Clicks tell you what got attention. Conversion tracking tells you what made money.
        </SectionHead>

        <div className="conversions-content">
          <div className="conversions-text">
            <ol className="conversions-points">
              {POINTS.map((point, index) => (
                <li key={point.title} className="conversions-point">
                  <span className="conversions-point-number" aria-hidden="true">
                    0{index + 1}
                  </span>
                  <div>
                    <h3>{point.title}</h3>
                    <p>{point.text}</p>
                  </div>
                </li>
              ))}
            </ol>

            <div>
              <p className="conversions-setup">
                To set it up, add a small script to your website or send events from your server.
                {guide && (
                  <>
                    {' '}
                    <a href={guide} {...EXTERNAL} className="text-link">
                      Read the setup guide
                    </a>
                  </>
                )}
              </p>
              <a href="#pricing" className="btn btn-secondary">
                Compare plans
                <ArrowRightIcon width={18} height={18} />
              </a>
            </div>
          </div>

          <figure className="funnel frame" aria-label="Example funnel from click to purchase">
            <figcaption className="funnel-header frame-head">
              <div>
                <span className="funnel-title">
                  <Address>go.yourbrand.com/newsletter</Address>
                </span>
                <span className="funnel-delta tabular">{activeSegment.delta}</span>
              </div>
              <span className="example-label">Example</span>
            </figcaption>

            <div className="view-switch" role="group" aria-label="Filter example funnel by device">
              {FUNNEL_SEGMENTS.map((segment) => (
                <button
                  key={segment.id}
                  type="button"
                  className={`view-option${segment.id === activeSegment.id ? ' is-active' : ''}`}
                  aria-pressed={segment.id === activeSegment.id}
                  onClick={() => setSegmentId(segment.id)}
                >
                  {segment.label}
                </button>
              ))}
            </div>

            <ol className="funnel-steps tabular">
              {activeSegment.steps.map((step, index) => (
                <li key={step.name} className="funnel-step-item">
                  <div className="funnel-step">
                    <span className="funnel-step-name">
                      <span className="funnel-step-index">0{index + 1}</span>
                      {step.name}
                      {step.timing && <span className="funnel-timing">{step.timing}</span>}
                    </span>
                    <span className="funnel-step-values">
                      <strong>{step.count}</strong>{' '}
                      <span className="funnel-share">{step.share}%</span>
                    </span>
                  </div>
                  <div className="funnel-track" aria-hidden="true">
                    <div
                      className={`funnel-bar funnel-bar-step-${index}`}
                      style={{ width: `${Math.max(step.share, 5)}%` }}
                    />
                  </div>
                </li>
              ))}
            </ol>

            <dl className="funnel-totals tabular">
              <div className="funnel-total-revenue">
                <dt className="small-label">Net revenue</dt>
                <dd>{activeSegment.netRevenue}</dd>
                <dd className="funnel-total-sub">{activeSegment.refunds}</dd>
              </div>
              <div>
                <dt className="small-label">Average value</dt>
                <dd>{activeSegment.avgValue}</dd>
                <dd className="funnel-total-sub">Per completed order</dd>
              </div>
            </dl>
          </figure>
        </div>
      </div>
    </section>
  );
};

export default Conversions;
