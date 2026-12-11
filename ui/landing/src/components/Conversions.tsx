import React from 'react';
import './Conversions.css';
import { ArrowRightIcon, CheckIcon } from './Icons';
import { DOCS_URL, EXTERNAL } from '../config/links';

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

// Made-up figures for the illustration, which is labelled "Example". Each
// share is the step's count divided by the clicks.
const EXAMPLE_STEPS = [
  { name: 'Clicks', count: '1,240', share: 100 },
  { name: 'Added to cart', count: '310', share: 25 },
  { name: 'Purchase', count: '62', share: 5 },
];

const Conversions: React.FC = () => {
  return (
    <section id="conversions" className="conversions section">
      <div className="container">
        <span className="section-eyebrow">Conversion tracking</span>
        <h2 className="section-title">Follow every link from click to sale</h2>
        <p className="section-subtitle">
          Clicks tell you what got attention. Conversion tracking tells you what made money.
        </p>

        <div className="conversions-content">
          <div className="conversions-text">
            <ul className="conversions-points">
              {POINTS.map((point) => (
                <li key={point.title} className="conversions-point">
                  <CheckIcon width={20} height={20} aria-hidden="true" />
                  <div>
                    <h3>{point.title}</h3>
                    <p>{point.text}</p>
                  </div>
                </li>
              ))}
            </ul>
            <p className="conversions-setup">
              To set it up, add a small script to your website or send events from your server.{' '}
              <a href={`${DOCS_URL}/api/conversion-tracking`} {...EXTERNAL}>Read the setup guide</a>
            </p>
            <p className="pro-label">Included in the Pro plan</p>
          </div>

          <figure className="funnel" aria-label="Example funnel from click to purchase">
            <figcaption className="funnel-header">
              <span className="funnel-title">go.yourbrand.com/newsletter</span>
              <span className="example-label">Example</span>
            </figcaption>
            <ol className="funnel-steps">
              {EXAMPLE_STEPS.map((step) => (
                <li key={step.name}>
                  <p className="funnel-step">
                    <span>{step.name}</span>
                    <span>
                      <strong>{step.count}</strong> <span className="funnel-share">{step.share}%</span>
                    </span>
                  </p>
                  <div className="funnel-track" aria-hidden="true">
                    <div className="funnel-bar" style={{ width: `${step.share}%` }} />
                  </div>
                </li>
              ))}
            </ol>
            <dl className="funnel-totals">
              <div>
                <dt>Net revenue</dt>
                <dd>€3,038</dd>
              </div>
              <div>
                <dt>Average value</dt>
                <dd>€49</dd>
              </div>
            </dl>
          </figure>
        </div>

        <div className="conversions-cta">
          <a href="#pricing" className="btn btn-secondary">
            Compare plans
            <ArrowRightIcon width={18} height={18} />
          </a>
        </div>
      </div>
    </section>
  );
};

export default Conversions;
