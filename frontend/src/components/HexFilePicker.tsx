import React, { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { HexFileInfo } from '../types';

interface HexFilePickerProps {
  disabled?: boolean;
  hexInfo: HexFileInfo | null;
  hexError: string | null;
  isInspecting: boolean;
  onFileSelected: (filePath: string) => void;
  onClearFile: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  return `${(bytes / 1024).toFixed(2)} KB (${bytes.toLocaleString()} bytes)`;
}

function formatHexAddress(addr: number): string {
  return `0x${addr.toString(16).toUpperCase().padStart(8, '0')}`;
}

export const HexFilePicker: React.FC<HexFilePickerProps> = ({
  disabled = false,
  hexInfo,
  hexError,
  isInspecting,
  onFileSelected,
  onClearFile,
}) => {
  const [isDragging, setIsDragging] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    const setupDragDrop = async () => {
      try {
        unlisten = await getCurrentWebview().onDragDropEvent((event) => {
          if (disabled) return;
          if (event.payload.type === 'enter' || event.payload.type === 'over') {
            setIsDragging(true);
          } else if (event.payload.type === 'leave') {
            setIsDragging(false);
          } else if (event.payload.type === 'drop') {
            setIsDragging(false);
            const droppedPath = event.payload.paths?.[0];
            if (droppedPath) {
              onFileSelected(droppedPath);
            }
          }
        });
      } catch (err) {
        console.warn('Drag-and-drop listener unavailable:', err);
      }
    };

    setupDragDrop();
    return () => {
      if (unlisten) unlisten();
    };
  }, [disabled, onFileSelected]);

  const handleBrowse = async () => {
    if (disabled) return;
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [
          {
            name: 'Intel HEX Firmware',
            extensions: ['hex'],
          },
        ],
      });

      if (typeof selected === 'string' && selected.length > 0) {
        onFileSelected(selected);
      }
    } catch (err) {
      console.error('Failed to open file dialog:', err);
    }
  };

  return (
    <div className="w-full max-w-5xl mx-auto font-sans text-slate-100">
      <div className="mb-4">
        <h2 className="text-2xl font-bold tracking-tight text-white mb-1">2. Firmware File (.hex)</h2>
        <p className="text-sm text-slate-400">
          Choose or drop a compiled Intel HEX file from your computer to flash directly onto the board.
        </p>
      </div>

      <div
        onClick={!hexInfo ? handleBrowse : undefined}
        className={`
          relative rounded-2xl border-2 border-dashed p-6 transition-all duration-200
          ${disabled ? 'opacity-50 cursor-not-allowed border-slate-800 bg-slate-900/40' : ''}
          ${
            !disabled && isDragging
              ? 'border-blue-400 bg-blue-500/10 shadow-[0_0_25px_rgba(59,130,246,0.2)]'
              : !disabled && hexError
                ? 'border-red-500/60 bg-red-950/20'
                : !disabled && hexInfo
                  ? 'border-emerald-500/50 bg-slate-800/60'
                  : !disabled
                    ? 'border-slate-700 bg-slate-800/40 hover:border-blue-500/60 hover:bg-slate-800/70 cursor-pointer'
                    : ''
          }
        `}
      >
        {isInspecting ? (
          <div className="flex items-center justify-center py-6 gap-3 text-slate-300">
            <div className="w-5 h-5 border-2 border-blue-400 border-t-transparent rounded-full animate-spin" />
            <span className="text-sm font-medium">Validating Intel HEX image...</span>
          </div>
        ) : hexInfo ? (
          <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
            <div className="space-y-2 min-w-0">
              <div className="flex items-center gap-2.5">
                <span className="inline-flex items-center px-2.5 py-0.5 text-xs font-bold uppercase tracking-wider rounded-md bg-emerald-500/15 border border-emerald-500/30 text-emerald-400">
                  Valid .HEX
                </span>
                <span className="text-lg font-semibold text-white truncate">{hexInfo.name}</span>
              </div>
              <p className="text-xs text-slate-400 font-mono truncate" title={hexInfo.path}>
                {hexInfo.path}
              </p>
              <div className="flex flex-wrap gap-3 pt-1 text-xs text-slate-300">
                <span className="px-2.5 py-1 rounded-lg bg-slate-900 border border-slate-700">
                  Size: <strong>{formatBytes(hexInfo.imageSizeBytes)}</strong>
                </span>
                <span className="px-2.5 py-1 rounded-lg bg-slate-900 border border-slate-700 font-mono">
                  Range: {formatHexAddress(hexInfo.startAddress)} → {formatHexAddress(hexInfo.endAddress)}
                </span>
              </div>
            </div>

            <div className="flex gap-2 shrink-0">
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  handleBrowse();
                }}
                className="px-4 py-2 text-xs font-semibold text-slate-200 bg-slate-700 hover:bg-slate-600 rounded-xl transition-colors"
              >
                Change File
              </button>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onClearFile();
                }}
                className="px-3 py-2 text-xs font-semibold text-slate-400 hover:text-white bg-slate-900 border border-slate-700 hover:border-slate-500 rounded-xl transition-colors"
              >
                Clear
              </button>
            </div>
          </div>
        ) : (
          <div className="flex flex-col items-center justify-center py-6 text-center">
            <div className="w-12 h-12 rounded-full bg-blue-500/10 border border-blue-500/30 flex items-center justify-center mb-3">
              <svg className="w-6 h-6 text-blue-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth={2}
                  d="M7 16a4 4 0 01-.88-7.903A5 5 0 1115.9 6L16 6a5 5 0 011 9.9M15 13l-3-3m0 0l-3 3m3-3v12"
                />
              </svg>
            </div>
            <p className="text-base font-semibold text-slate-100 mb-1">
              {disabled ? 'Select a target board first' : 'Drop your .hex file here or click to browse'}
            </p>
            <p className="text-xs text-slate-400 mb-4">Intel HEX (*.hex) firmware images</p>
            <button
              type="button"
              disabled={disabled}
              onClick={(e) => {
                e.stopPropagation();
                handleBrowse();
              }}
              className="px-5 py-2.5 text-sm font-semibold text-white bg-blue-600 hover:bg-blue-500 disabled:bg-slate-700 disabled:text-slate-400 rounded-xl transition-colors"
            >
              Browse .hex File
            </button>
          </div>
        )}
      </div>

      {hexError && (
        <div className="mt-3 p-3.5 rounded-xl bg-red-950/50 border border-red-500/40 text-red-300 text-sm">
          {hexError}
        </div>
      )}
    </div>
  );
};
