import type { Mock, MockInstance } from 'vitest';
import { render, screen, fireEvent, waitFor, within } from '@testing-library/react';
import QRCodeDesigner from './QRCodeDesigner';
import { apiService } from '../services/api';
import QRCodeStyling from 'qr-code-styling';

let mockQrInstance: any;

// The Vitest config sets `mockReset: true`, which wipes any
// `mockImplementation` set inside a `vi.mock(...)` factory before the
// first test even runs - so the constructor mock's behavior is (re)applied
// in `beforeEach` instead of baked into the factory here.
vi.mock('qr-code-styling', () => ({ default: vi.fn() }));

const mockShowToast = vi.fn();
vi.mock('../contexts/AlertContext', () => ({
  useAlert: () => ({ showToast: mockShowToast }),
}));

vi.mock('../services/api', () => ({
  apiService: {
    routes: {
      qr: {
        getSettings: vi.fn(),
        updateSettings: vi.fn(),
        getUploadUrl: vi.fn(),
        getLogoUploadUrl: vi.fn(),
      },
    },
  },
}));

const mockGetSettings = apiService.routes.qr.getSettings as Mock;
const mockUpdateSettings = apiService.routes.qr.updateSettings as Mock;
const mockGetUploadUrl = apiService.routes.qr.getUploadUrl as Mock;
const mockGetLogoUploadUrl = apiService.routes.qr.getLogoUploadUrl as Mock;

const DRAWING = '<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024"><rect width="5"/></svg>';

const readBlob = (blob: Blob): Promise<string> =>
  new Promise((resolve) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.readAsText(blob);
  });

// jsdom loads no images: a file named "damaged" is one the browser cannot draw.
const urls = new Map<string, Blob>();
class FakeImage {
  onload?: () => void;
  onerror?: () => void;
  set src(url: string) {
    const damaged = (urls.get(url) as File)?.name?.startsWith('damaged');
    Promise.resolve().then(() => (damaged ? this.onerror : this.onload)?.());
  }
}
const RealImage = global.Image;

const pick = (name: string) =>
  fireEvent.change(document.querySelector('.qr-file-input') as HTMLInputElement, {
    target: { files: [new File(['fake'], name, { type: 'image/png' })] },
  });
const settings = { dot_style: 'rounded', fg_color: '#000000', bg_color: '#ffffff', size: 280 };
const LOGO = 'https://images.example.com/route-images/o/r1/qr-logo.png';
const saveButton = () => screen.getByRole('button', { name: /^save$/i });
const loaded = () => waitFor(() => expect(screen.queryByText('Loading settings...')).not.toBeInTheDocument());
const lastDrawing = () => {
  const updates = mockQrInstance.update.mock.calls;
  return updates.length ? updates[updates.length - 1][0] : (QRCodeStyling as unknown as Mock).mock.calls[0][0];
};

describe('QRCodeDesigner', () => {
  let consoleError: MockInstance;
  afterEach(() => {
    global.Image = RealImage;
    window.__APP_ENV__ = undefined;
    consoleError.mockRestore();
  });

  beforeEach(() => {
    mockQrInstance = undefined;
    urls.clear();
    global.Image = FakeImage as any;
    Blob.prototype.text = function text(this: Blob) { return readBlob(this); };
    consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    HTMLAnchorElement.prototype.click = vi.fn();
    (QRCodeStyling as unknown as Mock).mockImplementation(function () {
      mockQrInstance = {
        append: vi.fn(),
        update: vi.fn(),
        getRawData: vi.fn().mockResolvedValue(new Blob([DRAWING], { type: 'image/svg+xml' })),
      };
      return mockQrInstance;
    });
    global.URL.createObjectURL = vi.fn((blob: Blob) => {
      const url = `blob:${urls.size + 1}`;
      urls.set(url, blob);
      return url;
    }) as any;
    global.URL.revokeObjectURL = vi.fn();
    global.fetch = vi.fn().mockResolvedValue({ ok: true, blob: () => Promise.resolve(new Blob(['logo'])) });
  });

  it('defaults content to the example URL, editable when no url prop is given', () => {
    render(<QRCodeDesigner />);
    const input = screen.getByPlaceholderText('https://...') as HTMLInputElement;
    expect(input.value).toBe('https://example.com');
    expect(input).not.toHaveAttribute('readonly');

    fireEvent.change(input, { target: { value: 'https://custom.example.com' } });
    expect(input.value).toBe('https://custom.example.com');
  });

  it('uses the provided url as fixed, read-only content', () => {
    render(<QRCodeDesigner url="https://fixed.example.com" />);
    const input = screen.getByPlaceholderText('https://...') as HTMLInputElement;
    expect(input.value).toBe('https://fixed.example.com');
    expect(input).toHaveAttribute('readonly');
  });

  it('marks the selected dot style as active', () => {
    render(<QRCodeDesigner />);
    expect(screen.getByRole('button', { name: 'Rounded' }).className).toContain('active');

    fireEvent.click(screen.getByRole('button', { name: 'Dots' }));
    expect(screen.getByRole('button', { name: 'Dots' }).className).toContain('active');
    expect(screen.getByRole('button', { name: 'Rounded' }).className).not.toContain('active');
  });

  it('clicking a preset color updates the foreground color text input', () => {
    render(<QRCodeDesigner />);
    fireEvent.click(screen.getByTitle('#3b82f6'));

    const colorTextInputs = screen.getAllByDisplayValue('#3b82f6');
    expect(colorTextInputs.length).toBeGreaterThan(0);
  });

  it('names the preset colors and marks the chosen one', () => {
    render(<QRCodeDesigner />);
    const names = within(screen.getByRole('group', { name: 'Preset colors' })).getAllByRole('button').map((b) => b.getAttribute('aria-label'));
    expect(names).toEqual(['Black', 'Navy', 'Blue', 'Green', 'Purple', 'Red', 'Orange', 'Yellow']);
    fireEvent.click(screen.getByRole('button', { name: 'Blue' }));
    expect(screen.getByRole('button', { name: 'Blue' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Black' })).toHaveAttribute('aria-pressed', 'false');
  });

  it('draws the code from the settings alone', () => {
    render(<QRCodeDesigner url="https://go.example/x" />);
    expect(QRCodeStyling).toHaveBeenCalledWith({
      width: 1024,
      height: 1024,
      type: 'svg',
      data: 'https://go.example/x',
      dotsOptions: { color: '#000000', type: 'rounded' },
      backgroundOptions: { color: '#ffffff' },
      cornersSquareOptions: { type: 'square', color: '#000000' },
      cornersDotOptions: { type: 'square', color: '#000000' },
      qrOptions: { errorCorrectionLevel: 'M' },
      image: undefined,
      imageOptions: { hideBackgroundDots: false, imageSize: 0, margin: 0 },
    });
  });

  it('updates the size label when the slider changes', () => {
    render(<QRCodeDesigner />);
    expect(screen.getByText('280px')).toBeInTheDocument();

    const slider = document.querySelector('.qr-size-slider') as HTMLInputElement;
    fireEvent.change(slider, { target: { value: '400' } });
    expect(screen.getByText('400px')).toBeInTheDocument();
    expect(QRCodeStyling).toHaveBeenCalledTimes(1);
    expect(mockQrInstance.update).not.toHaveBeenCalled();
  });

  it('rejects a non-image file with a warning toast', () => {
    render(<QRCodeDesigner />);
    const fileInput = document.querySelector('.qr-file-input') as HTMLInputElement;
    const textFile = new File(['hello'], 'notes.txt', { type: 'text/plain' });

    fireEvent.change(fileInput, { target: { files: [textFile] } });

    expect(mockShowToast).toHaveBeenCalledWith('Please select a PNG, JPG, GIF, WebP or SVG image.', 'warning');
    expect(screen.queryByText('notes.txt')).not.toBeInTheDocument();
  });

  it('accepts an image file, shows its name and a Remove button, and clears it on Remove', async () => {
    render(<QRCodeDesigner />);
    const fileInput = document.querySelector('.qr-file-input') as HTMLInputElement;
    const imageFile = new File(['fake'], 'logo.png', { type: 'image/png' });

    fireEvent.change(fileInput, { target: { files: [imageFile] } });

    expect(await screen.findByText('logo.png')).toBeInTheDocument();
    await waitFor(() => expect(lastDrawing().image).toBe('blob:1'));
    expect(global.URL.createObjectURL).toHaveBeenCalledWith(imageFile);

    fireEvent.click(screen.getByRole('button', { name: /remove/i }));
    expect(global.URL.revokeObjectURL).toHaveBeenCalledWith('blob:1');
    expect(screen.queryByText('logo.png')).not.toBeInTheDocument();
  });

  it.each([['image/jpeg', 'jpg'], ['image/svg+xml', 'svg'], ['image/webp', 'webp']])('asks for an upload URL for %s', async (type, extension) => {
    mockGetSettings.mockResolvedValue(settings);
    mockGetLogoUploadUrl.mockResolvedValue({ url: 'https://upload.example.com/logo', expires_at: '' });
    mockGetUploadUrl.mockResolvedValue({ url: 'https://upload.example.com/qr', expires_at: '' });
    render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);
    await loaded();
    fireEvent.change(document.querySelector('.qr-file-input') as HTMLInputElement, { target: { files: [new File(['x'], 'logo', { type })] } });
    await screen.findByText('logo');
    fireEvent.click(saveButton());
    await waitFor(() => expect(mockUpdateSettings).toHaveBeenCalled());
    expect(mockGetLogoUploadUrl).toHaveBeenCalledWith('w1', 'r1', extension);
    expect((global.fetch as Mock).mock.calls[0][1].headers).toEqual({ 'Content-Type': type });
  });

  it('has no Save button when no routeId is given', () => {
    render(<QRCodeDesigner />);
    expect(screen.queryByRole('button', { name: /^save$/i })).not.toBeInTheDocument();
  });

  it('loads existing settings for a routeId and shows a loading state while in flight', async () => {
    let resolveSettings: (v: any) => void;
    mockGetSettings.mockReturnValue(new Promise((resolve) => { resolveSettings = resolve; }));

    render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);
    expect(screen.getByText('Loading settings...')).toBeInTheDocument();

    resolveSettings!({ dot_style: 'dots', fg_color: '#111111', bg_color: '#eeeeee', size: 320 });
    await waitFor(() => expect(screen.queryByText('Loading settings...')).not.toBeInTheDocument());

    expect(screen.getByRole('button', { name: 'Dots' }).className).toContain('active');
    expect(screen.getByText('320px')).toBeInTheDocument();
  });

  it('falls back to defaults when loading settings fails', async () => {
    mockGetSettings.mockRejectedValue(new Error('not found'));
    render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);

    await waitFor(() => expect(screen.queryByText('Loading settings...')).not.toBeInTheDocument());
    expect(screen.getByRole('button', { name: 'Rounded' }).className).toContain('active');
  });

  it('saves settings (no logo change): uploads the QR SVG and calls updateSettings, showing a success toast', async () => {
    mockGetSettings.mockResolvedValue({ dot_style: 'rounded', fg_color: '#000000', bg_color: '#ffffff', size: 280 });
    mockGetUploadUrl.mockResolvedValue({ url: 'https://upload.example.com/qr', expires_at: '' });
    mockUpdateSettings.mockResolvedValue(undefined);

    render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);
    await waitFor(() => expect(screen.queryByText('Loading settings...')).not.toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: /^save$/i }));

    await waitFor(() => expect(mockUpdateSettings).toHaveBeenCalled());
    expect(mockGetLogoUploadUrl).not.toHaveBeenCalled();
    expect(global.fetch).toHaveBeenCalledWith(
      'https://upload.example.com/qr',
      expect.objectContaining({ method: 'PUT' })
    );
    expect(mockUpdateSettings).toHaveBeenCalledWith('w1', 'r1', expect.objectContaining({
      dot_style: 'rounded',
      fg_color: '#000000',
      bg_color: '#ffffff',
      size: 280,
    }));
    expect(mockShowToast).toHaveBeenCalledWith('QR code settings saved successfully', 'success');
  });

  it('saves settings with a changed logo: uploads the logo first and takes its address from the upload URL', async () => {
    window.__APP_ENV__ = { REACT_APP_ROUTE_IMAGES_BASE_URL: 'https://images.example.com' };
    mockGetSettings.mockResolvedValue({ dot_style: 'rounded', fg_color: '#000000', bg_color: '#ffffff', size: 280 });
    mockGetLogoUploadUrl.mockResolvedValue({ url: 'https://images.example.com/route-images/owner1/route1/qr-logo.png?X-Amz-Signature=abc', expires_at: '' });
    mockGetUploadUrl.mockResolvedValue({ url: 'https://upload.example.com/qr', expires_at: '' });
    mockUpdateSettings.mockResolvedValue(undefined);

    render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);
    await waitFor(() => expect(screen.queryByText('Loading settings...')).not.toBeInTheDocument());

    const fileInput = document.querySelector('.qr-file-input') as HTMLInputElement;
    const imageFile = new File(['fake'], 'logo.png', { type: 'image/png' });
    fireEvent.change(fileInput, { target: { files: [imageFile] } });
    await screen.findByText('logo.png');

    fireEvent.click(screen.getByRole('button', { name: /^save$/i }));

    await waitFor(() => expect(mockUpdateSettings).toHaveBeenCalled());
    expect(mockGetLogoUploadUrl).toHaveBeenCalledWith('w1', 'r1', 'png');
    expect(global.fetch).toHaveBeenCalledWith(
      'https://images.example.com/route-images/owner1/route1/qr-logo.png?X-Amz-Signature=abc',
      expect.objectContaining({ method: 'PUT', body: imageFile })
    );
    expect(mockUpdateSettings).toHaveBeenCalledWith(
      'w1',
      'r1',
      expect.objectContaining({ center_image_url: expect.stringMatching(/^https:\/\/images\.example\.com\/route-images\/owner1\/route1\/qr-logo\.png\?v=\d+$/) })
    );
  });

  it('shows an error toast and logs when saving fails', async () => {
    mockGetSettings.mockResolvedValue({ dot_style: 'rounded', fg_color: '#000000', bg_color: '#ffffff', size: 280 });
    mockGetUploadUrl.mockRejectedValue(new Error('upload failed'));

    render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);
    await waitFor(() => expect(screen.queryByText('Loading settings...')).not.toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: /^save$/i }));

    await waitFor(() => expect(mockShowToast).toHaveBeenCalledWith('Failed to save QR code settings', 'error'));
    expect(consoleError).toHaveBeenCalled();
  });

  it('downloads the drawing at the chosen size', async () => {
    render(<QRCodeDesigner />);
    fireEvent.change(screen.getByRole('slider'), { target: { value: '400' } });
    fireEvent.click(screen.getByRole('button', { name: /download svg/i }));

    await waitFor(() => expect(HTMLAnchorElement.prototype.click).toHaveBeenCalled());
    const file = await readBlob(urls.get('blob:1') as Blob);
    expect(file).toContain('width="400" height="400" viewBox="0 0 1024 1024"');
    expect(file).toContain('<rect width="5"/>');
  });

  it('saves the drawing at the chosen size', async () => {
    mockGetSettings.mockResolvedValue({ ...settings, size: 400 });
    mockGetUploadUrl.mockResolvedValue({ url: 'https://upload.example.com/qr', expires_at: '' });
    render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);
    await loaded();
    fireEvent.click(saveButton());

    await waitFor(() => expect(mockUpdateSettings).toHaveBeenCalled());
    const file = await readBlob((global.fetch as Mock).mock.calls[0][1].body);
    expect(file).toContain('width="400" height="400" viewBox="0 0 1024 1024"');
  });

  describe('with a saved logo', () => {
    const open = async () => {
      mockGetSettings.mockResolvedValue({ ...settings, center_image_url: LOGO });
      mockGetUploadUrl.mockResolvedValue({ url: 'https://upload.example.com/qr', expires_at: '' });
      mockGetLogoUploadUrl.mockResolvedValue({ url: 'https://upload.example.com/logo', expires_at: '' });
      const view = render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);
      expect(saveButton()).toBeDisabled();
      expect(screen.getByRole('button', { name: /download svg/i })).toBeDisabled();
      await loaded();
      return view;
    };

    it('shows it, past the browser cache, and keeps its address when saved unchanged', async () => {
      await open();
      expect(global.fetch).toHaveBeenCalledWith(LOGO, { cache: 'reload' });
      await waitFor(() => expect(lastDrawing().image).toBe('blob:1'));

      fireEvent.click(saveButton());
      await waitFor(() => expect(mockUpdateSettings).toHaveBeenCalledWith('w1', 'r1', { ...settings, center_image_url: LOGO }));
      expect(mockGetLogoUploadUrl).not.toHaveBeenCalled();
    });

    it.each([
      ['is missing', () => Promise.resolve({ ok: false, status: 404 })],
      ['cannot be reached', () => Promise.reject(new TypeError('Failed to fetch'))],
    ])('draws the code without a logo that %s, and saves once it is removed', async (_, answer) => {
      (global.fetch as Mock).mockImplementationOnce(answer);
      await open();
      expect(screen.getByRole('alert')).toHaveTextContent('could not be loaded');
      expect(lastDrawing().image).toBeUndefined();
      expect(saveButton()).toBeDisabled();

      fireEvent.click(screen.getByRole('button', { name: 'Remove' }));
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
      fireEvent.click(saveButton());
      await waitFor(() => expect(mockUpdateSettings).toHaveBeenCalledWith('w1', 'r1', { ...settings, center_image_url: undefined }));
    });

    it('can replace a logo that is missing', async () => {
      (global.fetch as Mock).mockResolvedValueOnce({ ok: false, status: 404 });
      await open();
      pick('new.png');
      await screen.findByText('new.png');
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
      expect(saveButton()).toBeEnabled();
    });

    it('keeps the logo when the chosen file is damaged', async () => {
      await open();
      pick('damaged.png');
      await waitFor(() => expect(mockShowToast).toHaveBeenCalledWith(expect.stringContaining('cannot be read'), 'warning'));
      await waitFor(() => expect(lastDrawing().image).toBe('blob:1'));
      expect(screen.queryByText('damaged.png')).not.toBeInTheDocument();
      expect(saveButton()).toBeEnabled();
    });

    it.each(['logo', 'qr'])('reports a refused %s upload, leaves the settings, and uploads again on the next save', async (refused) => {
      await open();
      pick('new.png');
      await screen.findByText('new.png');
      const fetchMock = global.fetch as Mock;
      fetchMock.mockImplementation((url: string) => Promise.resolve({ ok: !url.endsWith(`/${refused}`), status: 403 }));
      fireEvent.click(saveButton());
      await waitFor(() => expect(mockShowToast).toHaveBeenCalledWith('Failed to save QR code settings', 'error'));
      expect(mockUpdateSettings).not.toHaveBeenCalled();
      expect(mockShowToast).not.toHaveBeenCalledWith(expect.anything(), 'success');

      fetchMock.mockClear();
      fetchMock.mockResolvedValue({ ok: true });
      fireEvent.click(saveButton());
      await waitFor(() => expect(mockUpdateSettings).toHaveBeenCalled());
      expect(fetchMock.mock.calls.map(([url]) => url)).toEqual(['https://upload.example.com/logo', 'https://upload.example.com/qr']);
    });

    it('ignores the logo of a route that is no longer shown', async () => {
      let answer: (v: any) => void = () => {};
      (global.fetch as Mock).mockReturnValueOnce(new Promise((resolve) => { answer = resolve; }));
      mockGetSettings.mockResolvedValueOnce({ ...settings, center_image_url: LOGO }).mockResolvedValueOnce({ ...settings, size: 320 });
      const { rerender } = render(<QRCodeDesigner workspaceId="w1" routeId="r1" />);
      await waitFor(() => expect(global.fetch).toHaveBeenCalled());
      rerender(<QRCodeDesigner workspaceId="w1" routeId="r2" />);
      await screen.findByText('320px');
      answer({ ok: true, blob: () => Promise.resolve(new Blob(['logo'])) });
      await waitFor(() => expect(global.URL.revokeObjectURL).toHaveBeenCalledWith('blob:1'));
      expect(lastDrawing().image).toBeUndefined();
    });
  });
});
