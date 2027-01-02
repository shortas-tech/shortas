import React, { useState } from 'react';
import './Hero.css';
import { ArrowRightIcon, LinkIcon, QrCodeIcon, UsersIcon } from './Icons';
import { getSignUpUrl } from '../config/runtimeEnv';
import { track } from '../consent/analytics';

interface ExampleLink {
  link: string;
  channel: string;
  clicks: number;
  conversions: number;
  conversionRate: string;
  revenue: number;
  revenuePerClick: string;
}

// Made-up figures for the illustration, which is labelled "Example". The link
// with the most clicks earns the least: that is the point of the product.
const EXAMPLE_LINKS: ExampleLink[] = [
  {
    link: '/newsletter',
    channel: 'Email',
    clicks: 1240,
    conversions: 62,
    conversionRate: '5.0%',
    revenue: 3038,
    revenuePerClick: '€2.45',
  },
  {
    link: '/partners',
    channel: 'Partner',
    clicks: 860,
    conversions: 31,
    conversionRate: '3.6%',
    revenue: 1519,
    revenuePerClick: '€1.77',
  },
  {
    link: '/instagram',
    channel: 'Social',
    clicks: 4910,
    conversions: 9,
    conversionRate: '0.2%',
    revenue: 441,
    revenuePerClick: '€0.09',
  },
];

const MOST_CLICKS = Math.max(...EXAMPLE_LINKS.map((row) => row.clicks));
const MOST_REVENUE = Math.max(...EXAMPLE_LINKS.map((row) => row.revenue));

const number = (value: number) => value.toLocaleString('en-US');

const Bar: React.FC<{ kind: 'clicks' | 'revenue'; share: number }> = ({ kind, share }) => (
  <span className="ledger-track" aria-hidden="true">
    <span className={`ledger-fill is-${kind}`} style={{ width: `${share * 100}%` }} />
  </span>
);

type SortMode = 'revenue' | 'clicks';

const Hero: React.FC = () => {
  const [sortBy, setSortBy] = useState<SortMode>('revenue');
  const [selectedLink, setSelectedLink] = useState<string>('/newsletter');

  const sortedLinks = [...EXAMPLE_LINKS].sort((a, b) =>
    sortBy === 'revenue' ? b.revenue - a.revenue : b.clicks - a.clicks
  );

  const activeRow =
    EXAMPLE_LINKS.find((item) => item.link === selectedLink) || EXAMPLE_LINKS[0];

  return (
    <section className="hero" id="top">
      <div className="container">
        <div className="hero-intro">
          <div>
            <p className="hero-audience">
              <span className="duet-mark" aria-hidden="true" />
              For marketing teams and agencies
            </p>
            <h1 className="hero-title">
              Know which links <span className="hero-title-accent">bring in sales</span>
            </h1>
          </div>
          <div className="hero-lead">
            <p className="hero-subtitle">
              Put your campaigns on short links with your own domain, then see the clicks,
              conversions and revenue behind each one.
            </p>
            <div className="hero-actions">
              <a href={getSignUpUrl()} className="btn btn-brand btn-large" onClick={() => track('start_free', { place: 'hero' })}>
                Start free
                <ArrowRightIcon width={18} height={18} />
              </a>
              <a href="#pricing" className="btn btn-secondary btn-large">
                See pricing
              </a>
            </div>
            <p className="hero-note">
              Free to start, no credit card. Conversion tracking is included in Pro and Agency.
            </p>
          </div>
        </div>

        <figure className="ledger frame frame-duet" aria-label="Example report of three links">
          <figcaption className="frame-head">
            <span className="ledger-title">Spring sale</span>
            <span className="example-label">Example</span>
            <span className="ledger-total tabular">€4,998 attributed</span>
            <p className="ledger-legend">
              <span><span className="ledger-key is-clicks" aria-hidden="true" />Clicks</span>
              <span><span className="ledger-key is-revenue" aria-hidden="true" />Revenue</span>
            </p>
            <div className="options" role="group" aria-label="Sort example links">
              {(['revenue', 'clicks'] as SortMode[]).map((mode) => (
                <button
                  key={mode}
                  type="button"
                  className={`option${sortBy === mode ? ' is-active' : ''}`}
                  aria-pressed={sortBy === mode}
                  onClick={() => setSortBy(mode)}
                >
                  Sort by {mode}
                </button>
              ))}
            </div>
          </figcaption>

          {/* On phones the labels inside each row take over */}
          <div className="ledger-columns small-label" aria-hidden="true">
            <span>Rank</span>
            <span>Short link</span>
            <span>Clicks</span>
            <span>Conversions</span>
            <span>Revenue</span>
          </div>

          <ol className="ledger-rows">
            {sortedLinks.map((row, index) => {
              const isSelected = row.link === activeRow.link;
              return (
                <li key={row.link} className={`ledger-row${isSelected ? ' is-selected' : ''}`}>
                  <span className="ledger-rank" aria-hidden="true">#{index + 1}</span>
                  <button
                    type="button"
                    className="ledger-link"
                    aria-pressed={isSelected}
                    onClick={() => setSelectedLink(row.link)}
                  >
                    <span className="ledger-address">
                      <span className="ledger-domain">go.yourbrand.com</span>
                      <wbr />
                      {row.link}
                    </span>{' '}
                    <span className="ledger-channel">{row.channel}</span>
                  </button>
                  <dl className="ledger-figures tabular">
                    <div>
                      <dt className="small-label">Clicks</dt>
                      <dd className="ledger-clicks">
                        {number(row.clicks)}
                        <Bar kind="clicks" share={row.clicks / MOST_CLICKS} />
                      </dd>
                    </div>
                    <div>
                      <dt className="small-label">Conversions</dt>
                      <dd>{row.conversions}</dd>
                    </div>
                    <div>
                      <dt className="small-label">Revenue</dt>
                      <dd className="ledger-revenue">
                        €{number(row.revenue)}
                        <Bar kind="revenue" share={row.revenue / MOST_REVENUE} />
                      </dd>
                    </div>
                  </dl>
                </li>
              );
            })}
          </ol>

          <div className="ledger-foot">
            <p className="ledger-detail tabular" aria-live="polite">
              <span>Selected: <code>{activeRow.link}</code></span>
              <span>Conv. rate <strong>{activeRow.conversionRate}</strong></span>
              <span>Rev / click <strong>{activeRow.revenuePerClick}</strong></span>
            </p>
            <p className="ledger-insight">
              <span className="duet-mark" aria-hidden="true" />
              The most clicked link earned the least.
            </p>
          </div>
        </figure>

        <ul className="hero-highlights">
          <li><LinkIcon width={16} height={16} aria-hidden="true" /> Your own domains</li>
          <li><QrCodeIcon width={16} height={16} aria-hidden="true" /> Branded QR codes</li>
          <li><UsersIcon width={16} height={16} aria-hidden="true" /> Team workspaces</li>
        </ul>
      </div>
    </section>
  );
};

export default Hero;
