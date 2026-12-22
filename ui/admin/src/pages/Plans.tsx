import React from 'react';
import { Link } from 'react-router-dom';
import { AlertCircle, Plus } from 'lucide-react';
import { AdminPlan, api, formatPrice } from '../api';
import Pager from '../components/Pager';
import { useLoad } from '../components/useLoad';
import { useRows } from '../components/usePages';

/** "default" and "paid", where they apply. */
export const PlanBadges: React.FC<{ plan: AdminPlan }> = ({ plan }) => (
  <>
    {plan.isDefault && <span className="badge badge-ok">default</span>}
    {plan.linkedToPayment && (
      <span className="badge" title="Linked to a payment product">
        paid
      </span>
    )}
  </>
);

/** Every plan and how many users are on it. */
const Plans: React.FC = () => {
  const { data, error, loading } = useLoad(api.plans, []);
  const plans = useRows(data ?? []);

  return (
    <>
      <div className="page-header">
        <div className="page-header-main">
          <h1>Plans</h1>
          <p className="page-subtitle">What each plan allows, and how many users are on it.</p>
        </div>
        <Link to="/plans/new" className="btn btn-primary">
          <Plus size={15} aria-hidden="true" /> New plan
        </Link>
      </div>

      {error && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{error}</span>
        </div>
      )}
      {loading && !data && (
        <div className="loading-state">
          <span className="spinner" aria-hidden="true" />
          <span>Loading…</span>
        </div>
      )}
      {data && (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table-cards">
              <thead>
                <tr>
                  <th>Plan</th>
                  <th>Key</th>
                  <th>Price</th>
                  <th className="num">Users</th>
                </tr>
              </thead>
              <tbody>
                {plans.rows.map((p) => (
                  <tr key={p.id}>
                    <td>
                      <div className="cell-row">
                        <Link className="cell-primary" to={`/plans/${p.id}`}>
                          {p.name}
                        </Link>
                        <PlanBadges plan={p} />
                      </div>
                    </td>
                    <td data-label="Key"><span className="mono">{p.key}</span></td>
                    <td data-label="Price">{formatPrice(p.price)}</td>
                    <td data-label="Users" className="num">
                      <Link to={`/users?plan=${p.id}`}>{p.users.toLocaleString()}</Link>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
      <Pager label="Plans" {...plans.pager} />
    </>
  );
};

export default Plans;
