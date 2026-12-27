import { render, screen } from '@testing-library/react';
import Faq from './Faq';

const answer = (question: RegExp) =>
  screen.getByText(question, { selector: 'summary' }).closest('details') as HTMLElement;

describe('Faq', () => {
  it('is anchored at #faq for the header nav link to target', () => {
    const { container } = render(<Faq />);
    expect(container.querySelector('section#faq')).not.toBeNull();
  });

  it('says links keep working and analytics pause above the click limit', () => {
    render(<Faq />);
    const item = answer(/over my monthly clicks/i);
    expect(item).toHaveTextContent(/links keep redirecting and every click is still recorded/i);
    expect(item).toHaveTextContent(/analytics are paused until the next calendar month, or until you upgrade/i);
  });

  it('says existing things keep working at the other limits', () => {
    render(<Faq />);
    expect(answer(/reach another limit/i)).toHaveTextContent(/everything you already have keeps working/i);
  });

  it('says what cancelling does', () => {
    render(<Faq />);
    const item = answer(/when i cancel/i);
    expect(item).toHaveTextContent(/keep your plan until the end of the period you paid for/i);
    expect(item).toHaveTextContent(/above the free limits are suspended, not deleted/i);
  });

  it('says how to change between the paid plans', () => {
    render(<Faq />);
    const item = answer(/change between pro and agency/i);
    expect(item).toHaveTextContent(/upgrade applies at once, and you pay the difference for the rest of the month/i);
    expect(item).toHaveTextContent(/downgrade applies at the next renewal/i);
  });

  it("says the workspace owner's plan covers invited people", () => {
    render(<Faq />);
    const item = answer(/people i invite/i);
    expect(item).toHaveTextContent(/the plan of the workspace owner applies/i);
    expect(item).toHaveTextContent(/exception is ai assistants: each person who wants to connect one needs a paid plan of their own/i);
  });

  it('covers payment', () => {
    render(<Faq />);
    expect(answer(/how does payment work/i)).toHaveTextContent(/polar/i);
  });
});
