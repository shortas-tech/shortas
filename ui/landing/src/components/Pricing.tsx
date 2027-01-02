import React from 'react';
import './Pricing.css';
import { ArrowRightIcon, CheckIcon, MinusIcon } from './Icons';
import SectionHead from './SectionHead';
import { getDashboardUrl, getSalesEmail, getSignUpUrl } from '../config/runtimeEnv';
import { track } from '../consent/analytics';

interface PlanItem {
  label: string;
  included: boolean;
}

interface PricingOption {
  id: 'free' | 'pro' | 'agency' | 'dedicated';
  name: string;
  price: string;
  period?: string;
  description: string;
  items: PlanItem[];
  popular?: boolean;
  note?: string;
}

const included = (label: string): PlanItem => ({ label, included: true });
const excluded = (label: string): PlanItem => ({ label, included: false });

// Free, Pro and Agency mirror the plans the API seeds. Keep them in step with
// the migrations in api/migrations: Free is set in 20240110000000_plans.sql and
// 20240111000000_plan_route_click_limits.sql, the paid plans' current limits in
// 20240118000000_agency_plan.sql.
// Dedicated is not a plan in the database: it is arranged through sales.
export const PRICING_OPTIONS: PricingOption[] = [
  {
    id: 'free',
    name: 'Free',
    price: '0 EUR',
    description: 'For trying Shortas and small personal projects.',
    items: [
      included('50 links'),
      included('10,000 clicks per month'),
      included('1 custom domain'),
      included('1 workspace, 2 members'),
      included('Click analytics and QR codes'),
      excluded('Conversion tracking'),
      excluded('MCP server for AI assistants'),
      excluded('API access for your own programs'),
    ],
    note: 'No credit card required.',
  },
  {
    id: 'pro',
    name: 'Pro',
    price: '9 EUR',
    period: '/ month',
    description: 'For teams running campaigns on their own domains.',
    items: [
      included('1,000 links'),
      included('100,000 clicks per month'),
      included('3 custom domains'),
      included('3 workspaces, 10 members each'),
      included('Click analytics and QR codes'),
      included('Conversion tracking'),
      included('MCP server for AI assistants'),
      included('API access for your own programs'),
    ],
    popular: true,
    note: 'Billed monthly through Polar. Cancel anytime from the dashboard.',
  },
  {
    id: 'agency',
    name: 'Agency',
    price: '49 EUR',
    period: '/ month',
    description: 'For agencies running links for many clients.',
    items: [
      included('10,000 links'),
      included('1,000,000 clicks per month'),
      included('50 custom domains'),
      included('50 workspaces, 50 members each'),
      included('Click analytics and QR codes'),
      included('Conversion tracking'),
      included('MCP server for AI assistants'),
      included('API access for your own programs'),
    ],
    note: 'Billed monthly through Polar. Cancel anytime from the dashboard.',
  },
  {
    id: 'dedicated',
    name: 'Dedicated',
    price: 'Custom pricing',
    description: 'A managed, single-tenant Shortas instance run for you.',
    items: [
      included('Single-tenant instance on its own infrastructure'),
      included('Limits sized to your traffic, up to unlimited'),
      included('Your own domains with automatic TLS'),
      included('Everything in Agency'),
      included('Direct support from the team'),
    ],
  },
];

const SALES_SUBJECT = 'Shortas Dedicated instance';

const Pricing: React.FC = () => {
  const dashboardUrl = getDashboardUrl();
  // Signs the visitor in (or up), then sends them to checkout for the plan.
  const buyUrl = (plan: string) => `${dashboardUrl.replace(/\/+$/, '')}/?upgrade=${plan}`;
  const salesEmail = getSalesEmail();
  const salesHref = `mailto:${salesEmail}?subject=${encodeURIComponent(SALES_SUBJECT)}`;

  const cta = (option: PricingOption) => {
    switch (option.id) {
      case 'free':
        return (
          <a href={getSignUpUrl()} className="btn btn-secondary" onClick={() => track('select_plan', { plan: 'free' })}>
            Get started
          </a>
        );
      case 'pro':
        return (
          <a href={buyUrl('pro')} className="btn btn-brand btn-clicks" onClick={() => track('select_plan', { plan: 'pro' })}>
            Get Pro
            <ArrowRightIcon width={16} height={16} />
          </a>
        );
      case 'agency':
        return (
          <a href={buyUrl('agency')} className="btn btn-secondary" onClick={() => track('select_plan', { plan: 'agency' })}>
            Get Agency
          </a>
        );
      case 'dedicated':
        return (
          <a href={salesHref} className="btn btn-secondary">
            Contact sales
          </a>
        );
    }
  };

  return (
    <section id="pricing" className="pricing section section-alt">
      <div className="container">
        <SectionHead eyebrow="Pricing" title="Hosted Shortas, ready when you are">
          Let us run Shortas for you. Start free and move up as your links and traffic grow.
        </SectionHead>

        <div className="pricing-grid">
          {PRICING_OPTIONS.map((option) => (
            <article
              key={option.id}
              className={`pricing-card${option.popular ? ' pricing-card-popular' : ''}`}
              aria-labelledby={`pricing-${option.id}-name`}
            >
              {option.popular && <span className="pricing-badge">Most popular</span>}
              <h3 id={`pricing-${option.id}-name`} className="pricing-name">
                {option.name}
              </h3>
              <p className="pricing-price tabular" data-testid={`pricing-${option.id}-price`}>
                <span className="pricing-amount">{option.price}</span>
                {option.period && <span className="pricing-period"> {option.period}</span>}
              </p>
              <p className="pricing-description">{option.description}</p>

              <div className="pricing-divider" aria-hidden="true" />

              <ul className="pricing-items">
                {option.items.map((item) => (
                  <li
                    key={item.label}
                    className={item.included ? 'pricing-item' : 'pricing-item pricing-item-excluded'}
                  >
                    <span
                      className={
                        item.included ? 'pricing-check pricing-check-yes' : 'pricing-check pricing-check-no'
                      }
                      aria-hidden="true"
                    >
                      {item.included ? (
                        <CheckIcon width={13} height={13} />
                      ) : (
                        <MinusIcon width={13} height={13} />
                      )}
                    </span>
                    <span>
                      {item.included ? (
                        item.label
                      ) : (
                        <>
                          <span className="visually-hidden">Not included: </span>
                          {item.label}
                        </>
                      )}
                    </span>
                  </li>
                ))}
              </ul>

              <div className="pricing-cta">
                {cta(option)}
                {option.note && <p className="pricing-note">{option.note}</p>}
                {option.id === 'dedicated' && (
                  <p className="pricing-note">
                    or write to <span className="pricing-email">{salesEmail}</span>
                  </p>
                )}
              </div>
            </article>
          ))}
        </div>
      </div>
    </section>
  );
};

export default Pricing;
