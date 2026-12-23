import React from 'react';
import { Link } from 'react-router-dom';
import { ArrowLeft } from 'lucide-react';
import { wrapAddress } from './Address';

interface Props {
  title: string;
  /** The title is an address or host. */
  address?: boolean;
  subtitle?: React.ReactNode;
  /** The list this page belongs to. */
  back?: { to: string; label: string };
  /** Status labels beside the title. */
  labels?: React.ReactNode;
  /** Short facts under the title. */
  facts?: React.ReactNode[];
  /** The page's actions, on the right. */
  children?: React.ReactNode;
}

const PageHeader: React.FC<Props> = ({ title, address, subtitle, back, labels, facts, children }) => (
  <header>
    {back && (
      <Link to={back.to} className="back-link">
        <ArrowLeft size={14} aria-hidden="true" /> {back.label}
      </Link>
    )}
    <div className="page-header">
      <div className="page-heading">
        <div className="page-title-row">
          {address ? (
            <h1 className="page-title address" aria-label={title}>
              {wrapAddress(title)}
            </h1>
          ) : (
            <h1 className="page-title">{title}</h1>
          )}
          {labels}
        </div>
        {subtitle && <p className="page-subtitle">{subtitle}</p>}
        {facts && (
          <ul className="page-facts">
            {facts.map((fact, i) => (
              <li key={i}>{fact}</li>
            ))}
          </ul>
        )}
      </div>
      {children && <div className="page-actions">{children}</div>}
    </div>
  </header>
);

export default PageHeader;
