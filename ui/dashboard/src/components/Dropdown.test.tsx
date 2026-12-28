import { render, screen, fireEvent } from '@testing-library/react';
import Dropdown, { DropdownOption } from './Dropdown';

const options: DropdownOption[] = [
  { value: 'us', label: 'United States', group: 'Americas' },
  { value: 'ca', label: 'Canada', group: 'Americas' },
  { value: 'fr', label: 'France', group: 'Europe' },
  { value: 'de', label: 'Germany', group: 'Europe' },
];

describe('Dropdown', () => {
  it('shows the placeholder when no option matches the current value', () => {
    render(<Dropdown value="" options={options} onChange={vi.fn()} placeholder="Pick one" />);
    expect(screen.getByText('Pick one')).toBeInTheDocument();
  });

  it("shows the selected option's label", () => {
    render(<Dropdown value="fr" options={options} onChange={vi.fn()} />);
    expect(screen.getByText('France')).toBeInTheDocument();
  });

  it('opens the menu when the trigger is clicked, and renders options in a portal', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} />);
    expect(screen.queryByText('Germany')).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /united states/i }));
    expect(screen.getByText('Germany')).toBeInTheDocument();
  });

  it('shows group headers only when the group changes from the previous option', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /united states/i }));

    expect(screen.getAllByText('Americas')).toHaveLength(1);
    expect(screen.getAllByText('Europe')).toHaveLength(1);
  });

  it('calls onChange and closes the menu when an option is selected', () => {
    const onChange = vi.fn();
    render(<Dropdown value="us" options={options} onChange={onChange} />);
    fireEvent.click(screen.getByRole('button', { name: /united states/i }));

    fireEvent.click(screen.getByText('Germany'));

    expect(onChange).toHaveBeenCalledWith('de');
    expect(screen.queryByText('France')).not.toBeInTheDocument();
  });

  it('marks the currently selected option with the active class', () => {
    render(<Dropdown value="fr" options={options} onChange={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /france/i }));

    const activeOption = document.querySelector('.app-select-item-active');
    expect(activeOption).toHaveTextContent('France');
  });

  it('does not open when disabled', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} disabled />);
    fireEvent.click(screen.getByRole('button', { name: /united states/i }));
    expect(screen.queryByText('Germany')).not.toBeInTheDocument();
  });

  it('shows the empty message when there are no options', () => {
    render(<Dropdown value="" options={[]} onChange={vi.fn()} emptyMessage="Nothing here" />);
    fireEvent.click(screen.getByRole('button'));
    expect(screen.getByText('Nothing here')).toBeInTheDocument();
  });

  it('applies the error styling class to the trigger', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} error />);
    expect(screen.getByRole('button', { name: /united states/i }).className).toContain('app-select-error');
  });

  it('closes the menu on Escape', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /united states/i }));
    expect(screen.getByText('Germany')).toBeInTheDocument();

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.queryByText('Germany')).not.toBeInTheDocument();
  });

  it('closes the menu when clicking outside', () => {
    render(
      <div>
        <div data-testid="outside">outside</div>
        <Dropdown value="us" options={options} onChange={vi.fn()} />
      </div>
    );
    fireEvent.click(screen.getByRole('button', { name: /united states/i }));
    expect(screen.getByText('Germany')).toBeInTheDocument();

    fireEvent.mouseDown(screen.getByTestId('outside'));
    expect(screen.queryByText('Germany')).not.toBeInTheDocument();
  });

  it('closes on window resize', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /united states/i }));
    expect(screen.getByText('Germany')).toBeInTheDocument();

    fireEvent(window, new Event('resize'));
    expect(screen.queryByText('Germany')).not.toBeInTheDocument();
  });

  it('closes on an outside scroll but stays open for a scroll inside the menu', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /united states/i }));
    const menu = screen.getByText('Germany').closest('.app-select-menu')!;

    fireEvent.scroll(menu);
    expect(screen.getByText('Germany')).toBeInTheDocument();

    fireEvent.scroll(window);
    expect(screen.queryByText('Germany')).not.toBeInTheDocument();
  });

  it('narrows a searchable menu by label and picks the first match on Enter', () => {
    const onChange = vi.fn();
    render(<Dropdown value="us" options={options} onChange={onChange} searchable searchPlaceholder="Search countries" />);
    fireEvent.click(screen.getByRole('button'));
    const search = screen.getByRole('searchbox', { name: 'Search countries' });
    expect(search).toHaveFocus();
    fireEvent.change(search, { target: { value: 'fra' } });
    const items = Array.from(document.querySelectorAll('.app-select-item')).map((b) => b.textContent);
    expect(items).toEqual(['France']);
    fireEvent.keyDown(search, { key: 'Enter' });
    expect(onChange).toHaveBeenCalledWith('fr');
  });

  it('says when a search matches nothing, and starts empty on reopening', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} searchable />);
    const trigger = screen.getByRole('button');
    fireEvent.click(trigger);
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'zzz' } });
    expect(screen.getByText('No matches')).toBeInTheDocument();
    fireEvent.click(trigger);
    fireEvent.click(trigger);
    expect(screen.getByRole('searchbox')).toHaveValue('');
  });

  it('has no search box unless asked', () => {
    render(<Dropdown value="us" options={options} onChange={vi.fn()} />);
    fireEvent.click(screen.getByRole('button'));
    expect(screen.queryByRole('searchbox')).toBeNull();
  });

  it('hands the search to the caller when it searches on the server', () => {
    const onSearch = vi.fn();
    const { rerender } = render(<Dropdown value="" options={options} onChange={vi.fn()} searchable onSearch={onSearch} searching />);
    const trigger = screen.getAllByRole('button')[0];
    fireEvent.click(trigger);
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'zzz' } });
    expect(onSearch).toHaveBeenLastCalledWith('zzz');
    // Options are the caller's, not narrowed here.
    expect(document.querySelectorAll('.app-select-item')).toHaveLength(4);
    rerender(<Dropdown value="" options={[]} onChange={vi.fn()} searchable onSearch={onSearch} searching />);
    expect(screen.getByText('Searching…')).toBeInTheDocument();
    fireEvent.click(trigger);
    expect(onSearch).toHaveBeenLastCalledWith('');
  });

  it('keeps the selected label while server results leave it out', () => {
    const { rerender } = render(<Dropdown value="fr" options={options} onChange={vi.fn()} searchable onSearch={vi.fn()} />);
    rerender(<Dropdown value="fr" options={[options[0]]} onChange={vi.fn()} searchable onSearch={vi.fn()} />);
    expect(screen.getAllByRole('button')[0]).toHaveTextContent('France');
  });
});
