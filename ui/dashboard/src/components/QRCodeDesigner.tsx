import React, { useRef, useEffect, useId, useState, useCallback } from 'react';
import QRCodeStyling, { type DotType, type Options } from 'qr-code-styling';
import { Download, Save, Loader2 } from 'lucide-react';
import { useAlert } from '../contexts/AlertContext';
import { apiService, QrCodeSettingsDto } from '../services/api';
import { fetchImageUrl, LOGO_EXTENSIONS, publicUrl, resizeSvg, toImageUrl, uploadFile } from '../utils/qrImage';
import './QRCodeDesigner.css';

const DOT_STYLES: { value: DotType; label: string }[] = [
  { value: 'square', label: 'Square' },
  { value: 'rounded', label: 'Rounded' },
  { value: 'extra-rounded', label: 'Extra rounded' },
  { value: 'dots', label: 'Dots' },
  { value: 'classy', label: 'Classy' },
  { value: 'classy-rounded', label: 'Classy rounded' },
];

const PRESET_COLORS = [
  { value: '#000000', name: 'Black' },
  { value: '#1e3a5f', name: 'Navy' },
  { value: '#3b82f6', name: 'Blue' },
  { value: '#059669', name: 'Green' },
  { value: '#7c3aed', name: 'Purple' },
  { value: '#dc2626', name: 'Red' },
  { value: '#ea580c', name: 'Orange' },
  { value: '#ca8a04', name: 'Yellow' },
];

const DEFAULT_DATA = 'https://example.com';

/**
 * The code is always drawn at this size, and the chosen size is set on the
 * file. The library rounds modules to whole pixels, so drawing at the chosen
 * size would change the margin with every step of the slider.
 */
const DRAWING_SIZE = 1024;
const LOGO_MARGIN = 15;

interface QRCodeDesignerProps {
  /** When set, QR content is this URL and the content input is read-only */
  url?: string;
  /** The route whose settings are loaded and saved, and its workspace. */
  routeId?: string;
  workspaceId?: string;
  /** Owner ID for storage paths */
  ownerId?: string;
  /** Adds a Cancel button that leaves the designer. */
  onCancel?: () => void;
}

const QRCodeDesigner: React.FC<QRCodeDesignerProps> = ({ url, routeId, workspaceId, ownerId, onCancel }) => {
  const { showToast } = useAlert();
  const id = useId();
  const containerRef = useRef<HTMLDivElement>(null);
  const qrRef = useRef<QRCodeStyling | null>(null);
  const [data, setData] = useState(DEFAULT_DATA);
  const effectiveData = url !== undefined && url !== '' ? url : data;
  const [dotStyle, setDotStyle] = useState<DotType>('rounded');
  const [fgColor, setFgColor] = useState('#000000');
  const [bgColor, setBgColor] = useState('#ffffff');
  const [size, setSize] = useState(280);
  /** The logo in the preview: an object URL of an image known to load. */
  const [centerImage, setCenterImage] = useState<string | undefined>(undefined);
  /** The logo of the saved settings, by its stored address. */
  const [savedLogoUrl, setSavedLogoUrl] = useState<string | undefined>(undefined);
  const [savedLogoFailed, setSavedLogoFailed] = useState(false);
  const [imageFile, setImageFile] = useState<File | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [logoChanged, setLogoChanged] = useState(false);
  // Counts the logos asked for, so that only the last one is shown.
  const logoRequest = useRef(0);

  const buildOptions = useCallback(
    (): Partial<Options> => ({
      width: DRAWING_SIZE,
      height: DRAWING_SIZE,
      type: 'svg',
      data: effectiveData || ' ',
      dotsOptions: { color: fgColor, type: dotStyle },
      backgroundOptions: { color: bgColor },
      cornersSquareOptions: { type: dotStyle === 'dots' ? 'dot' : 'square', color: fgColor },
      cornersDotOptions: { type: dotStyle === 'dots' ? 'dot' : 'square', color: fgColor },
      qrOptions: { errorCorrectionLevel: centerImage ? 'H' : 'M' },
      image: centerImage,
      imageOptions: centerImage
        ? { hideBackgroundDots: true, imageSize: 0.4, margin: LOGO_MARGIN }
        : { hideBackgroundDots: false, imageSize: 0, margin: 0 },
    }),
    [effectiveData, dotStyle, fgColor, bgColor, centerImage]
  );

  // Load settings when routeId changes
  useEffect(() => {
    if (!routeId || !workspaceId) return;

    let current = true;
    const load = async () => {
      setIsLoading(true);
      const settings = await apiService.routes.qr.getSettings(workspaceId, routeId).catch(() => null);
      if (!current) return;
      // Without saved settings the defaults stay.
      if (settings?.dot_style) setDotStyle(settings.dot_style as DotType);
      if (settings?.fg_color) setFgColor(settings.fg_color);
      if (settings?.bg_color) setBgColor(settings.bg_color);
      if (settings?.size) setSize(settings.size);
      if (settings?.center_image_url) {
        setSavedLogoUrl(settings.center_image_url);
        try {
          const image = await fetchImageUrl(settings.center_image_url);
          if (!current) {
            URL.revokeObjectURL(image);
            return;
          }
          setCenterImage(image);
        } catch (err) {
          if (!current) return;
          console.error('Failed to load the QR logo:', err);
          setSavedLogoFailed(true);
        }
      }
      setIsLoading(false);
    };
    load();
    return () => { current = false; };
  }, [routeId, workspaceId]);

  /** What the preview shows, at the chosen size. */
  const exportSvg = useCallback(async (): Promise<Blob> => {
    const drawing = await qrRef.current?.getRawData('svg');
    if (!drawing) throw new Error('There is no QR code to export');
    return resizeSvg(drawing as Blob, size);
  }, [size]);

  // Save handler
  const handleSave = useCallback(async () => {
    if (!routeId || !workspaceId) return;

    setIsSaving(true);
    try {
      const svg = await exportSvg();

      // 1. Upload logo if changed
      let centerImageUrl = savedLogoUrl;
      if (logoChanged && imageFile) {
        const logoUpload = await apiService.routes.qr.getLogoUploadUrl(workspaceId, routeId, LOGO_EXTENSIONS[imageFile.type]);
        await uploadFile(logoUpload.url, imageFile, imageFile.type);
        centerImageUrl = publicUrl(logoUpload.url);
      }

      // 2. Upload QR SVG
      const upload = await apiService.routes.qr.getUploadUrl(workspaceId, routeId);
      await uploadFile(upload.url, svg, 'image/svg+xml');

      // 3. Save settings
      const settings: QrCodeSettingsDto = {
        dot_style: dotStyle,
        fg_color: fgColor,
        bg_color: bgColor,
        size,
        center_image_url: centerImageUrl,
      };
      await apiService.routes.qr.updateSettings(workspaceId, routeId, settings);

      setSavedLogoUrl(centerImageUrl);
      setLogoChanged(false);
      showToast('QR code settings saved successfully', 'success');
    } catch (err) {
      console.error('Failed to save QR settings:', err);
      showToast('Failed to save QR code settings', 'error');
    } finally {
      setIsSaving(false);
    }
  }, [routeId, workspaceId, exportSvg, dotStyle, fgColor, bgColor, size, savedLogoUrl, imageFile, logoChanged, showToast]);

  useEffect(() => {
    if (!containerRef.current) return;
    const opts = buildOptions();
    if (!qrRef.current) {
      qrRef.current = new QRCodeStyling(opts);
      qrRef.current.append(containerRef.current);
    } else {
      qrRef.current.update(opts);
    }
  }, [buildOptions]);

  // Frees the logo when another replaces it, and when the designer closes.
  useEffect(() => {
    return () => {
      if (centerImage) URL.revokeObjectURL(centerImage);
    };
  }, [centerImage]);

  useEffect(() => () => { logoRequest.current += 1; }, []);

  const handleImageChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    if (!LOGO_EXTENSIONS[file.type]) {
      showToast('Please select a PNG, JPG, GIF, WebP or SVG image.', 'warning');
      return;
    }
    const request = ++logoRequest.current;
    try {
      const image = await toImageUrl(file);
      if (request !== logoRequest.current) {
        URL.revokeObjectURL(image);
        return;
      }
      setImageFile(file);
      setCenterImage(image);
      setSavedLogoFailed(false);
      setLogoChanged(true);
    } catch {
      if (request === logoRequest.current) showToast('This image cannot be read. Please choose another one.', 'warning');
    }
  };

  const clearImage = () => {
    logoRequest.current += 1;
    setCenterImage(undefined);
    setImageFile(null);
    setSavedLogoUrl(undefined);
    setSavedLogoFailed(false);
    setLogoChanged(true);
  };

  const handleDownload = async () => {
    try {
      const url = URL.createObjectURL(await exportSvg());
      const link = document.createElement('a');
      link.href = url;
      link.download = 'qrcode.svg';
      link.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      console.error('Failed to download the QR code:', err);
      showToast('Failed to download the QR code', 'error');
    }
  };

  return (
    <div className="qr-designer">
      <section className="qr-designer-controls" aria-label="Settings">
        <div className="field">
          <label className="field-label" htmlFor={`${id}-content`}>Content (URL or text)</label>
          <input
            id={`${id}-content`}
            type="text"
            className="form-control"
            value={effectiveData}
            onChange={(e) => setData(e.target.value)}
            placeholder="https://..."
            readOnly={url !== undefined && url !== ''}
          />
        </div>

        <div className="field">
          <span className="field-label" id={`${id}-dots`}>Dots style</span>
          <div className="option-group" role="group" aria-labelledby={`${id}-dots`}>
            {DOT_STYLES.map(({ value, label }) => (
              <button
                key={value}
                type="button"
                className={`option-btn${dotStyle === value ? ' active' : ''}`}
                aria-pressed={dotStyle === value}
                onClick={() => setDotStyle(value)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="qr-color-row">
          {([
            ['Foreground', fgColor, setFgColor],
            ['Background', bgColor, setBgColor],
          ] as const).map(([label, color, setColor]) => (
            <div key={label} className="field">
              <label className="field-label" htmlFor={`${id}-${label}`}>{label}</label>
              <div className="qr-color-inputs">
                <input
                  type="color"
                  className="qr-color-swatch"
                  aria-label={`Pick the ${label.toLowerCase()} colour`}
                  value={color}
                  onChange={(e) => setColor(e.target.value)}
                />
                <input
                  id={`${id}-${label}`}
                  type="text"
                  className="form-control address"
                  value={color}
                  onChange={(e) => setColor(e.target.value)}
                />
              </div>
            </div>
          ))}
        </div>

        <div className="field">
          <span className="field-label" id={`${id}-presets`}>Preset colors</span>
          <div className="qr-preset-row" role="group" aria-labelledby={`${id}-presets`}>
            {PRESET_COLORS.map(({ value, name }) => (
              <button
                key={value}
                type="button"
                className="qr-preset-swatch"
                style={{ backgroundColor: value }}
                onClick={() => setFgColor(value)}
                aria-pressed={fgColor.toLowerCase() === value}
                aria-label={name}
                title={value}
              />
            ))}
          </div>
        </div>

        <div className="field">
          <label className="field-label" htmlFor={`${id}-size`}>Size (px)</label>
          <div className="qr-size">
            <input
              id={`${id}-size`}
              type="range"
              className="qr-size-slider"
              min={120}
              max={512}
              step={8}
              value={size}
              onChange={(e) => setSize(Number(e.target.value))}
            />
            <span>{size}px</span>
          </div>
        </div>

        <div className="field">
          <span className="field-label">Center image (logo)</span>
          <div className="qr-image-actions">
            <label className="btn btn-outline qr-file-btn">
              <input type="file" accept={Object.keys(LOGO_EXTENSIONS).join(',')} className="qr-file-input" onChange={handleImageChange} disabled={isLoading || isSaving} />
              Choose image
            </label>
            {(centerImage || savedLogoFailed) && (
              <button type="button" className="btn btn-outline" onClick={clearImage} disabled={isSaving}>
                Remove
              </button>
            )}
            {imageFile && <span className="field-hint">{imageFile.name}</span>}
          </div>
          {savedLogoFailed && (
            <p className="field-error" role="alert">
              The saved logo could not be loaded. To save, choose another image or remove the logo.
            </p>
          )}
        </div>

        <div className="qr-actions">
          <button type="button" className="btn btn-primary" onClick={handleDownload} disabled={isLoading}>
            <Download size={16} aria-hidden="true" />
            Download SVG
          </button>
          {routeId && (
            <button type="button" className="btn btn-outline" onClick={handleSave} disabled={isSaving || isLoading || savedLogoFailed}>
              {isSaving ? <Loader2 size={16} className="icon-spin" aria-hidden="true" /> : <Save size={16} aria-hidden="true" />}
              {isSaving ? 'Saving...' : 'Save'}
            </button>
          )}
          {onCancel && (
            <button type="button" className="btn btn-outline" onClick={onCancel}>
              Cancel
            </button>
          )}
        </div>
      </section>

      <section className="qr-designer-preview" aria-label="Preview">
        <div className="qr-preview-head">
          <span>Preview</span>
          <span>{size} × {size} px</span>
        </div>
        {isLoading && (
          <div className="qr-loading" role="status">
            <Loader2 size={24} className="icon-spin" aria-hidden="true" />
            <span>Loading settings...</span>
          </div>
        )}
        <div
          className="qr-preview-inner"
          ref={containerRef}
          role="img"
          aria-label={`QR code for ${effectiveData}`}
          style={{ opacity: isLoading ? 0.3 : 1 }}
        />
      </section>
    </div>
  );
};

export default QRCodeDesigner;
