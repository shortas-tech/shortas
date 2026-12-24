import React from 'react';
import { pathSegments, RouteAddress } from '../utils/routeAddress';
import './Address.css';

/**
 * A route's address, its path standing out from the domain. It wraps between
 * segments first, so a word is only split when it is longer than the line.
 */
const Address: React.FC<{ address: RouteAddress }> = ({ address: { domain, path, full } }) => {
  if (!full) return <div className="cs-unknown">Unknown route</div>;
  return (
    <div className="address cs-address">
      {domain && <span className="cs-segment">{path ? `${domain}/` : domain}</span>}
      {pathSegments(path).map((segment, i) => (
        <span key={i} className="cs-segment cs-path">{segment}</span>
      ))}
    </div>
  );
};

export default Address;
