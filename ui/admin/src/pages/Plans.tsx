import React from 'react';
import { Link } from 'react-router-dom';
import { Plus } from 'lucide-react';
import { AdminPlan, api, formatPrice } from '../api';
import LedgerTable, { Cell, Column, Row } from '../components/LedgerTable';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { LoadState } from '../components/States';
import StatusLabel from '../components/StatusLabel';
import { useLoad } from '../components/useLoad';
import { useRows } from '../components/usePages';

/** "default" and "paid", where they apply. */
export const PlanBadges: React.FC<{ plan: AdminPlan }> = ({ plan }) => (
  <>
    {plan.is_default && <StatusLabel tone="good">default</StatusLabel>}
    {plan.linked_to_payment && (
      <StatusLabel tone="info" title="Linked to a payment product">
        paid
      </StatusLabel>
    )}
  </>
);

const COLUMNS: Column[] = [{ name: 'Plan' }, { name: 'Key' }, { name: 'Users', num: true }, { name: 'Price' }];

/** Every plan and how many users are on it. */
const Plans: React.FC = () => {
  const { data, error, loading } = useLoad(api.plans, []);
  const plans = useRows(data ?? []);

  return (
    <>
      <PageHeader title="Plans" subtitle="What each plan allows, and how many users are on it.">
        <Link to="/plans/new" className="btn btn-primary">
          <Plus size={14} aria-hidden="true" /> New plan
        </Link>
      </PageHeader>

      <LoadState error={error} loading={loading && !data} />
      {data && (
        <LedgerTable opens columns={COLUMNS}>
          {plans.rows.map((p) => (
            <Row key={p.id}>
              <Cell>
                <span className="row">
                  <Link className="ledger-name" to={`/plans/${p.id}`}>
                    {p.name}
                  </Link>
                  <PlanBadges plan={p} />
                </span>
              </Cell>
              <Cell label="Key">
                <span className="address">{p.key}</span>
              </Cell>
              <Cell label="Users" num>
                <Link to={`/users?plan=${p.id}`}>{p.users.toLocaleString()}</Link>
              </Cell>
              <Cell label="Price" wide>{formatPrice(p.price)}</Cell>
            </Row>
          ))}
        </LedgerTable>
      )}
      <Pager label="Plans" {...plans.pager} />
    </>
  );
};

export default Plans;
