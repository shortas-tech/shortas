import React, { useState } from 'react';
import './Features.css';
import { ChevronDownIcon } from './Icons';
import QrExample from './QrExample';
import RoutingExample from './RoutingExample';
import SectionHead from './SectionHead';
import useIsNarrow from '../hooks/useIsNarrow';

interface Feature {
  id: string;
  name: string;
  text: string;
  /** Keywords, shown on wide screens only */
  details?: string;
  Example?: React.FC;
}

const FEATURES: Feature[] = [
  {
    id: 'routing',
    name: 'Conditional routing',
    text: 'Send one link to different pages by country, OS, device, browser, language, schedule or a percentage split, and compare how each branch performs.',
    Example: RoutingExample,
  },
  {
    id: 'domains',
    name: 'Custom domains with automatic certificates',
    text: 'Verify your own domain with guided TXT and CNAME records. Shortas issues and renews its HTTPS certificate, and you can set your own index and 404 pages.',
    details: 'Guided DNS checks · Automatic certificates · Custom index and 404 pages',
  },
  {
    id: 'qr',
    name: 'QR code designer',
    text: 'Style a QR code for any link: choose colors, a dot style and a center logo, then download a crisp SVG for print, packaging and slides.',
    Example: QrExample,
  },
  {
    id: 'analytics',
    name: 'Click analytics and live clickstream',
    text: 'Separate clicks, 30-minute sessions and distinct visitors, filter out bots, and spot in-app browsers such as Instagram and LinkedIn. Read heatmaps and world maps, or watch clicks arrive every 5 seconds.',
    details: 'Human vs. bot split · In-app browsers · Heatmaps · Live clickstream',
  },
  {
    id: 'checks',
    name: 'Link checks',
    text: 'Destinations are checked for known threats, and a link is blocked when one is found.',
    details: 'Automatic checks · Blocked links shown in the dashboard',
  },
  {
    id: 'previews',
    name: 'Social previews and redirect codes',
    text: 'Set the title, description and image that Slack, WhatsApp and X show for a link, organize links with tags, and pick 301, 302, 307 or 308 redirects.',
    details: 'Custom previews · Tags · 301 / 302 / 307 / 308',
  },
];

const Features: React.FC = () => {
  // On phones each description opens under its name; on wide screens all show
  const isNarrow = useIsNarrow();
  const [openIds, setOpenIds] = useState<string[]>([FEATURES[0].id]);

  const toggle = (id: string) =>
    setOpenIds((ids) => (ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id]));

  return (
    <section id="features" className="features section section-alt" aria-labelledby="features-heading">
      <div className="container">
        <SectionHead eyebrow="Features" title="Everything inside your link dashboard" titleId="features-heading">
          Routing, custom domains, QR codes, analytics and link checks, together in one place.
        </SectionHead>

        <ol className="features-list">
          {FEATURES.map(({ id, name, text, details, Example }, index) => {
            const isOpen = !isNarrow || openIds.includes(id);
            const panelId = `feature-${id}`;
            const title = (
              <>
                <span className="feature-number" aria-hidden="true">0{index + 1}</span>
                <span>{name}</span>
              </>
            );
            return (
              <li key={id} className="feature">
                <h3 className="feature-name">
                  {isNarrow ? (
                    <button
                      type="button"
                      className="feature-toggle"
                      aria-expanded={isOpen}
                      aria-controls={panelId}
                      onClick={() => toggle(id)}
                    >
                      {title}
                      <ChevronDownIcon width={17} height={17} className="feature-chevron" aria-hidden="true" />
                    </button>
                  ) : (
                    title
                  )}
                </h3>
                <div id={panelId} className="feature-body" hidden={!isOpen}>
                  <p className="feature-text">{text}</p>
                  {details && <p className="feature-details">{details}</p>}
                  {Example && <Example />}
                </div>
              </li>
            );
          })}
        </ol>
      </div>
    </section>
  );
};

export default Features;
