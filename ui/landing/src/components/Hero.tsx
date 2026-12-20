import React, { useState } from 'react';
import './Hero.css';
import {
  ArrowRightIcon,
  LinkIcon,
  QrCodeIcon,
  TrendingUpIcon,
  UsersIcon,
} from './Icons';
import { getDashboardUrl } from '../config/runtimeEnv';

interface ExampleLink {
  link: string;
  channel: string;
  clicks: string;
  clicksNum: number;
  conversions: string;
  conversionRate: string;
  revenue: string;
  revenueNum: number;
  revenuePerClick: string;
  revenueShare: number;
  clickShare: number;
}

// Made-up figures for the illustration, which is labelled "Example". The link
// with the most clicks earns the least: that is the point of the product.
const EXAMPLE_LINKS: ExampleLink[] = [
  {
    link: '/newsletter',
    channel: 'Email',
    clicks: '1,240',
    clicksNum: 1240,
    conversions: '62',
    conversionRate: '5.0%',
    revenue: '€3,038',
    revenueNum: 3038,
    revenuePerClick: '€2.45',
    revenueShare: 100,
    clickShare: 25,
  },
  {
    link: '/partners',
    channel: 'Partner',
    clicks: '860',
    clicksNum: 860,
    conversions: '31',
    conversionRate: '3.6%',
    revenue: '€1,519',
    revenueNum: 1519,
    revenuePerClick: '€1.77',
    revenueShare: 50,
    clickShare: 18,
  },
  {
    link: '/instagram',
    channel: 'Social',
    clicks: '4,910',
    clicksNum: 4910,
    conversions: '9',
    conversionRate: '0.2%',
    revenue: '€441',
    revenueNum: 441,
    revenuePerClick: '€0.09',
    revenueShare: 15,
    clickShare: 100,
  },
];

type SortMode = 'revenue' | 'clicks';

const Hero: React.FC = () => {
  const [sortBy, setSortBy] = useState<SortMode>('revenue');
  const [selectedLink, setSelectedLink] = useState<string>('/newsletter');

  const sortedLinks = [...EXAMPLE_LINKS].sort((a, b) =>
    sortBy === 'revenue' ? b.revenueNum - a.revenueNum : b.clicksNum - a.clicksNum
  );

  const activeRow =
    EXAMPLE_LINKS.find((item) => item.link === selectedLink) || EXAMPLE_LINKS[0];

  return (
    <section className="hero" id="top">
      <div className="hero-bg" aria-hidden="true">
        <div className="hero-grid-pattern" />
        <div className="hero-glow hero-glow-primary" />
        <div className="hero-glow hero-glow-amber" />
      </div>

      <div className="container">
        <div className="hero-content">
          <div className="hero-text">
            <div className="hero-badge">
              <span className="hero-badge-dot" aria-hidden="true" />
              For marketing teams and agencies
            </div>
            <h1 className="hero-title">
              Know which links
              <span className="gradient-text"> bring in sales</span>
            </h1>
            <p className="hero-subtitle">
              Put your campaigns on short links with your own domain, then see the clicks,
              conversions and revenue behind each one.
            </p>
            <div className="hero-actions">
              <a href={getDashboardUrl()} className="btn btn-brand btn-large">
                Start free
                <ArrowRightIcon width={18} height={18} />
              </a>
              <a href="#pricing" className="btn btn-secondary btn-large">
                See pricing
              </a>
            </div>
            <p className="hero-note">
              Free to start, no credit card. Conversion tracking is included in Pro.
            </p>
            <div className="hero-highlights">
              <div className="highlight">
                <span className="highlight-icon" aria-hidden="true">
                  <LinkIcon width={16} height={16} />
                </span>
                <span>Your own domains</span>
              </div>
              <div className="highlight">
                <span className="highlight-icon" aria-hidden="true">
                  <QrCodeIcon width={16} height={16} />
                </span>
                <span>Branded QR codes</span>
              </div>
              <div className="highlight">
                <span className="highlight-icon" aria-hidden="true">
                  <UsersIcon width={16} height={16} />
                </span>
                <span>Team workspaces</span>
              </div>
            </div>
          </div>

          <div className="hero-visual">
            <figure className="hero-report" aria-label="Example report of three links">
              <div className="hero-report-chrome" aria-hidden="true">
                <div className="hero-report-dots">
                  <span />
                  <span />
                  <span />
                </div>
                <span className="hero-report-chrome-path">campaigns / spring-sale</span>
              </div>

              <figcaption className="hero-report-header">
                <div className="hero-report-heading">
                  <span className="hero-report-title">Spring sale</span>
                  <span className="hero-report-total tabular">
                    <TrendingUpIcon width={13} height={13} aria-hidden="true" />
                    €4,998 attributed
                  </span>
                </div>
                <span className="example-label">Example</span>
              </figcaption>

              <div className="hero-report-controls" role="group" aria-label="Sort example links">
                <button
                  type="button"
                  className={`hero-sort-btn${sortBy === 'revenue' ? ' is-active' : ''}`}
                  aria-pressed={sortBy === 'revenue'}
                  onClick={() => setSortBy('revenue')}
                >
                  Sort by revenue
                </button>
                <button
                  type="button"
                  className={`hero-sort-btn${sortBy === 'clicks' ? ' is-active' : ''}`}
                  aria-pressed={sortBy === 'clicks'}
                  onClick={() => setSortBy('clicks')}
                >
                  Sort by clicks
                </button>
              </div>

              <ul className="hero-report-links">
                {sortedLinks.map((row, idx) => {
                  const isSelected = row.link === activeRow.link;
                  const barWidth = sortBy === 'revenue' ? row.revenueShare : row.clickShare;
                  return (
                    <li
                      key={row.link}
                      className={`hero-report-link${isSelected ? ' is-selected' : ''}`}
                    >
                      <button
                        type="button"
                        className="hero-report-row-btn"
                        aria-pressed={isSelected}
                        onClick={() => setSelectedLink(row.link)}
                      >
                        <div className="hero-report-row-top">
                          <p className="hero-report-url">
                            <span className="hero-report-rank">#{idx + 1}</span>
                            <span className="hero-report-domain">go.yourbrand.com</span>
                            {row.link}
                          </p>
                          <span className="hero-report-channel">{row.channel}</span>
                        </div>
                        <dl className="hero-report-figures tabular">
                          <div>
                            <dt>Clicks</dt>
                            <dd>{row.clicks}</dd>
                          </div>
                          <div>
                            <dt>Conversions</dt>
                            <dd>{row.conversions}</dd>
                          </div>
                          <div className="hero-report-revenue">
                            <dt>Revenue</dt>
                            <dd>{row.revenue}</dd>
                          </div>
                        </dl>
                        <div className="hero-report-bar-track" aria-hidden="true">
                          <div
                            className={`hero-report-bar-fill${sortBy === 'revenue' ? ' is-revenue' : ' is-clicks'}`}
                            style={{ width: `${barWidth}%` }}
                          />
                        </div>
                      </button>
                    </li>
                  );
                })}
              </ul>

              <div className="hero-report-detail tabular" aria-live="polite">
                <span className="hero-report-detail-label">
                  Selected: <code>{activeRow.link}</code>
                </span>
                <div className="hero-report-detail-metrics">
                  <span>Conv. rate <strong>{activeRow.conversionRate}</strong></span>
                  <span>Rev / click <strong>{activeRow.revenuePerClick}</strong></span>
                </div>
              </div>

              <p className="hero-report-insight">
                <span className="hero-insight-dot" aria-hidden="true" />
                The most clicked link earned the least.
              </p>
            </figure>
          </div>
        </div>
      </div>
    </section>
  );
};

export default Hero;
