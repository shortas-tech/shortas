import React, { useRef, useEffect, useId, useState, useCallback } from 'react';
import QRCodeStyling, { type DotType, type Options } from 'qr-code-styling';
import { Download, Save, Loader2 } from 'lucide-react';
import { useAlert } from '../contexts/AlertContext';
import { apiService, QrCodeSettingsDto } from '../services/api';
import { getRouteImagesBaseUrl } from '../config/runtimeEnv';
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

interface QRCodeDesignerProps {
  /** When set, QR content is this URL and the content input is read-only */
  url?: string;
  /** Route ID for loading/saving settings */
  routeId?: string;
  /** Owner ID for storage paths */
  ownerId?: string;
  /** Adds a Cancel button that leaves the designer. */
  onCancel?: () => void;
}

const QRCodeDesigner: React.FC<QRCodeDesignerProps> = ({ url, routeId, ownerId, onCancel }) => {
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
  const [centerImage, setCenterImage] = useState<string | undefined>(undefined);
  const [imageFile, setImageFile] = useState<File | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [logoChanged, setLogoChanged] = useState(false);

  const buildOptions = useCallback(
    (): Partial<Options> => ({
      width: size,
      height: size,
      type: 'svg',
      data: effectiveData || ' ',
      dotsOptions: { color: fgColor, type: dotStyle },
      backgroundOptions: { color: bgColor },
      cornersSquareOptions: { type: dotStyle === 'dots' ? 'dot' : 'square', color: fgColor },
      cornersDotOptions: { type: dotStyle === 'dots' ? 'dot' : 'square', color: fgColor },
      qrOptions: { errorCorrectionLevel: centerImage ? 'H' : 'M' },
      image: centerImage,
      imageOptions: centerImage
        ? { hideBackgroundDots: true, imageSize: 0.4, margin: 4 }
        : { hideBackgroundDots: false, imageSize: 0, margin: 0 },
    }),
    [effectiveData, dotStyle, fgColor, bgColor, size, centerImage]
  );

  // Load settings when routeId changes
  useEffect(() => {
    if (!routeId) return;

    setIsLoading(true);
    apiService.routes.qr.getSettings(routeId)
      .then((settings: QrCodeSettingsDto) => {
        if (settings.dotStyle) setDotStyle(settings.dotStyle as DotType);
        if (settings.fgColor) setFgColor(settings.fgColor);
        if (settings.bgColor) setBgColor(settings.bgColor);
        if (settings.size) setSize(settings.size);
        if (settings.centerImageUrl) {
          setCenterImage(settings.centerImageUrl);
        }
      })
      .catch(() => {
        // Use defaults if no settings found
      })
      .finally(() => {
        setIsLoading(false);
      });
  }, [routeId]);

  // Save handler
  const handleSave = useCallback(async () => {
    if (!routeId || !qrRef.current) return;

    setIsSaving(true);
    try {
      // 1. Upload logo if changed
      let centerImageUrl = centerImage;
      if (logoChanged && imageFile) {
        const logoUploadResponse = await apiService.routes.qr.getLogoUploadUrl(routeId, imageFile.type);
        await fetch(logoUploadResponse.url, {
          method: 'PUT',
          body: imageFile,
          headers: {
            'Content-Type': imageFile.type,
          },
        });
        // Construct the public URL for the logo
        centerImageUrl = `${getRouteImagesBaseUrl()}/route-images/${logoUploadResponse.key}`;
      }

      // 2. Upload QR SVG
      const svgBlob = await qrRef.current.getRawData('svg');
      if (svgBlob) {
        const uploadResponse = await apiService.routes.qr.getUploadUrl(routeId);
        await fetch(uploadResponse.url, {
          method: 'PUT',
          body: svgBlob,
          headers: {
            'Content-Type': 'image/svg+xml',
          },
        });
      }

      // 3. Save settings
      const settings: QrCodeSettingsDto = {
        dotStyle,
        fgColor,
        bgColor,
        size,
        centerImageUrl,
      };
      await apiService.routes.qr.updateSettings(routeId, settings);

      setLogoChanged(false);
      showToast('QR code settings saved successfully', 'success');
    } catch (err) {
      console.error('Failed to save QR settings:', err);
      showToast('Failed to save QR code settings', 'error');
    } finally {
      setIsSaving(false);
    }
  }, [routeId, dotStyle, fgColor, bgColor, size, centerImage, imageFile, logoChanged, showToast]);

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

  useEffect(() => {
    return () => {
      if (centerImage && centerImage.startsWith('blob:')) URL.revokeObjectURL(centerImage);
    };
  }, [centerImage]);

  const handleImageChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    if (!file.type.startsWith('image/')) {
      showToast('Please select an image file (PNG, JPG, SVG, etc.).', 'warning');
      return;
    }
    if (centerImage && centerImage.startsWith('blob:')) URL.revokeObjectURL(centerImage);
    setImageFile(file);
    setCenterImage(URL.createObjectURL(file));
    setLogoChanged(true);
    e.target.value = '';
  };

  const clearImage = () => {
    if (centerImage && centerImage.startsWith('blob:')) URL.revokeObjectURL(centerImage);
    setCenterImage(undefined);
    setImageFile(null);
    setLogoChanged(true);
  };

  const handleDownload = async () => {
    if (!qrRef.current) return;
    await qrRef.current.download({ name: 'qrcode', extension: 'svg' });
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
              <input type="file" accept="image/*" className="qr-file-input" onChange={handleImageChange} />
              Choose image
            </label>
            {centerImage && (
              <button type="button" className="btn btn-outline" onClick={clearImage}>
                Remove
              </button>
            )}
            {imageFile && <span className="field-hint">{imageFile.name}</span>}
          </div>
        </div>

        <div className="qr-actions">
          <button type="button" className="btn btn-primary" onClick={handleDownload}>
            <Download size={16} aria-hidden="true" />
            Download SVG
          </button>
          {routeId && (
            <button type="button" className="btn btn-outline" onClick={handleSave} disabled={isSaving}>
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
