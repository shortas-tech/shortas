import React, { useState } from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import FiguresChart, { ChartMode, dailyPoints, Figure, formatAxisNumber, Metric } from './FiguresChart';

// Each chart type prints what it is and the values it draws.
jest.mock('recharts', () => {
  const chart = (type: string) => ({ data, children }: any) => {
    const series = [children].flat(3).find((c: any) => c?.props?.name);
    return (
      <div data-testid="chart" data-type={type} data-name={series.props.name}>
        {data.map((p: any) => `${p.date}:${p[series.props.dataKey]}`).join(' ')}
      </div>
    );
  };
  const nothing = () => null;
  return {
    ResponsiveContainer: ({ children }: any) => children,
    AreaChart: chart('area'), BarChart: chart('bar'), LineChart: chart('line'),
    Area: nothing, Bar: nothing, Line: nothing, CartesianGrid: nothing, Tooltip: nothing, XAxis: nothing, YAxis: nothing,
  };
});

const daily = dailyPoints([
  { date: '2026-12-10T12:00:00', total_clicks: 40, unique_clicks: 30, unique_ips: 20, human_clicks: 38, bot_clicks: 2 },
  { date: '2026-12-11T12:00:00', total_clicks: 20, unique_clicks: 10, unique_ips: 10, human_clicks: 14, bot_clicks: 6 },
]);

const Page = () => {
  const [metric, setMetric] = useState<Metric>('clicks');
  const [mode, setMode] = useState<ChartMode>('area');
  return (
    <FiguresChart
      lead={[{ metric: 'clicks', label: 'Clicks', value: '60' }]}
      leadExtra={<Figure label="Net revenue (EUR)" value="€10.00" />}
      row={[
        { metric: 'sessions', label: 'Sessions', value: '40' },
        { metric: 'visitors', label: 'Visitors', value: '25' },
        { metric: 'human', label: 'Human (87%)', value: '52' },
        { metric: 'bot', label: 'Bot (13%)', value: '8' },
      ]}
      daily={daily}
      scope="for this route"
      metric={metric}
      onMetricChange={setMetric}
      mode={mode}
      onModeChange={setMode}
    />
  );
};

const figure = (name: RegExp) => screen.getByRole('button', { name });
const chart = () => screen.getByTestId('chart');
const summary = () => screen.getByRole('group', { name: 'Chart summary' });

it('starts with Clicks selected and drawn', () => {
  render(<Page />);
  expect(figure(/^Clicks/)).toHaveAttribute('aria-pressed', 'true');
  expect(figure(/^Sessions/)).toHaveAttribute('aria-pressed', 'false');
  expect(screen.getByRole('heading', { name: 'Clicks Over Time' })).toBeInTheDocument();
  expect(chart()).toHaveTextContent('Dec 10:40 Dec 11:20');
  expect(summary()).toHaveTextContent('Peak 40Avg 30/day');
});

it.each([
  [/^Sessions/, 'Sessions Over Time', 'Dec 10:30 Dec 11:10', 'Peak 30Avg 20/day'],
  [/^Visitors/, 'Visitors Over Time', 'Dec 10:20 Dec 11:10', 'Peak 20Avg 15/day'],
  [/^Human/, 'Human Clicks Over Time', 'Dec 10:38 Dec 11:14', 'Peak 38Avg 26/day'],
  [/^Bot/, 'Bot Clicks Over Time', 'Dec 10:2 Dec 11:6', 'Peak 6Avg 4/day'],
])('draws %s when it is selected', (name, title, values, figures) => {
  render(<Page />);
  fireEvent.click(figure(name));
  expect(figure(name)).toHaveAttribute('aria-pressed', 'true');
  expect(figure(/^Clicks/)).toHaveAttribute('aria-pressed', 'false');
  expect(screen.getByRole('heading', { name: title })).toBeInTheDocument();
  expect(chart()).toHaveTextContent(values);
  expect(summary()).toHaveTextContent(figures);
});

it('explains daily visitors, and only them', () => {
  render(<Page />);
  expect(screen.queryByText(/comes back on another day/)).toBeNull();
  fireEvent.click(figure(/^Visitors/));
  expect(screen.getByText(/comes back on another day counts on each of those days/)).toBeInTheDocument();
});

it('keeps the figure when the chart type changes', () => {
  render(<Page />);
  fireEvent.click(figure(/^Bot/));
  for (const type of ['Bar', 'Line', 'Area']) {
    fireEvent.click(screen.getByRole('button', { name: type }));
    expect(chart()).toHaveAttribute('data-type', type.toLowerCase());
    expect(chart()).toHaveAttribute('data-name', 'Bot clicks');
  }
});

it('offers no choice for a figure without daily values', () => {
  render(<Page />);
  expect(screen.getByText('Net revenue (EUR)')).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: /revenue/i })).toBeNull();
});

it('tells close axis values apart', () => {
  expect([500, 1000, 1500, 20000, 2500000].map(formatAxisNumber)).toEqual(['500', '1k', '1.5k', '20k', '2.5M']);
});
