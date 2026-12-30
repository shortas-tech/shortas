import { act, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Clickstream from './ClickstreamUnified';

const getAll = vi.hoisted(() => vi.fn());
const getStats = vi.hoisted(() => vi.fn());
vi.mock('../services/api', () => ({ apiService: { clickstream: { getAll, getStats } } }));
const workspace = vi.hoisted(() => ({ id: 'ws1' }));
vi.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => ({ workspaces: [], currentWorkspaceId: workspace.id, entitlements: null, plan: null }),
}));

const click = (name: string) => ({
  id: name, route_name: name, route_domain_name: 'sho.rt', created: new Date().toISOString(),
  dest: 'https://example.com', country: 'DE', is_unique: true, is_bot: false,
});

/** Answers `getAll` by hand, in any order. */
let requests: { from: string; answer: (names: string[]) => Promise<void>; fail: () => Promise<void> }[] = [];
let hidden = false;

const show = (visible: boolean) =>
  act(async () => {
    hidden = !visible;
    document.dispatchEvent(new Event('visibilitychange'));
  });
const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
const page = () => <MemoryRouter><Clickstream /></MemoryRouter>;
const listed = () => Array.from(document.querySelectorAll('.cs-path')).map((el) => el.textContent);

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(console, 'error').mockImplementation(() => {});
  vi.spyOn(document, 'hidden', 'get').mockImplementation(() => hidden);
  hidden = false;
  workspace.id = 'ws1';
  requests = [];
  getStats.mockResolvedValue({ total_clicks: 7, unique_clicks: 5, bot_clicks: 1 });
  getAll.mockImplementation((_: string, { from }: { from: string }) =>
    new Promise((resolve, reject) => {
      requests.push({
        from,
        answer: (names) => act(async () => resolve(names.map(click))),
        fail: () => act(async () => reject(new Error('unavailable'))),
      });
    }));
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

it('asks again 5 seconds after an answer, never while one is outstanding', async () => {
  render(page());
  await wait(8000);
  expect(requests).toHaveLength(1);
  await requests[0].answer(['a']);
  await wait(4900);
  expect(requests).toHaveLength(1);
  await wait(200);
  expect(requests).toHaveLength(2);
  // Pausing and resuming doesn't add a second one either
  fireEvent.click(screen.getByRole('button', { name: 'Pause' }));
  fireEvent.click(screen.getByRole('button', { name: 'Resume' }));
  await wait(20_000);
  expect(requests).toHaveLength(2);
  await requests[1].answer(['b', 'a']);
  expect(listed()).toEqual(['b', 'a']);
});

it('ignores a late answer for the period selected before', async () => {
  render(page());
  await requests[0].answer(['a']);
  fireEvent.click(screen.getByRole('button', { name: '30D' }));
  fireEvent.click(screen.getByRole('button', { name: '1H' }));
  expect(requests).toHaveLength(3);
  await requests[2].answer(['hour']);
  await requests[1].answer(['month']);
  expect(listed()).toEqual(['hour']);
});

it('ignores a late answer for another workspace', async () => {
  const { rerender } = render(page());
  await requests[0].answer(['a']);
  await wait(5000);
  workspace.id = 'ws2';
  rerender(page());
  expect(getAll).toHaveBeenLastCalledWith('ws2', expect.anything());
  await requests[2].answer(['theirs']);
  await requests[1].answer(['ours']);
  expect(listed()).toEqual(['theirs']);
});

it('rests in a hidden tab and loads as soon as it is shown', async () => {
  render(page());
  await requests[0].answer(['a']);
  await show(false);
  await wait(600_000);
  expect(requests).toHaveLength(1);
  await show(true);
  expect(requests).toHaveLength(2);
});

it('does not load in a tab that was opened in the background', async () => {
  hidden = true;
  render(page());
  await wait(60_000);
  expect(requests).toHaveLength(0);
  await show(true);
  expect(requests).toHaveLength(1);
});

it('stays paused when the tab is shown again', async () => {
  render(page());
  await requests[0].answer(['a']);
  fireEvent.click(screen.getByRole('button', { name: 'Pause' }));
  await show(false);
  await show(true);
  await wait(60_000);
  expect(requests).toHaveLength(1);
  fireEvent.click(screen.getByRole('button', { name: /refresh clickstream/i }));
  expect(requests).toHaveLength(2);
});

it('keeps its clicks when an update fails, and tries again', async () => {
  render(page());
  await requests[0].answer(['a']);
  getStats.mockRejectedValueOnce(new Error('unavailable'));
  await wait(5000);
  await requests[1].fail();
  expect(listed()).toEqual(['a']);
  expect(screen.getByText('7')).toBeInTheDocument();
  await wait(5000);
  await requests[2].answer(['b']);
  expect(listed()).toEqual(['b']);
});

it('says so when the first load fails, and recovers by itself', async () => {
  render(page());
  await requests[0].fail();
  expect(screen.getByText('Failed to load clickstream data')).toBeInTheDocument();
  await wait(5000);
  await requests[1].answer(['a']);
  expect(listed()).toEqual(['a']);
});
