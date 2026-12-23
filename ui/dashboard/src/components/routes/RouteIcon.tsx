import React from 'react';
import { Link2 } from 'lucide-react';
import { RouteDto } from '../../services/api';
import { faviconUrl } from './routeHelpers';

interface RouteIconProps {
  route: RouteDto;
  iconRefreshKey: number;
}

/** The route's favicon in a small box, or a link icon when it has none. */
const RouteIcon: React.FC<RouteIconProps> = ({ route, iconRefreshKey }) => {
  const url = faviconUrl(route, iconRefreshKey);
  const [failed, setFailed] = React.useState(false);
  React.useEffect(() => setFailed(false), [url]);
  return (
    <div className="rp-route-card-icon">
      {url && !failed ? (
        <img key={`favicon-${route.id}-${iconRefreshKey}`} src={url} alt="" onError={() => setFailed(true)} />
      ) : (
        <Link2 size={14} />
      )}
    </div>
  );
};

export default RouteIcon;
