import React from 'react';
import { Board, FlashTransport } from '../types';

interface BoardPickerProps {
  boards: Board[];
  selectedBoardId: string | null;
  selectedTransport: FlashTransport;
  onSelectBoard: (id: string) => void;
  onSelectTransport: (transport: FlashTransport) => void;
}

const TRANSPORT_LABELS: Record<FlashTransport, string> = {
  dfu: 'USB DFU (Direct USB)',
  swd: 'ST-Link (SWD)',
};

export const BoardPicker: React.FC<BoardPickerProps> = ({
  boards,
  selectedBoardId,
  selectedTransport,
  onSelectBoard,
  onSelectTransport,
}) => {
  const selectedBoard = boards.find((b) => b.id === selectedBoardId);

  return (
    <div className="w-full max-w-5xl mx-auto font-sans text-slate-100">
      <div className="mb-6">
        <h2 className="text-2xl font-bold tracking-tight text-white mb-1">1. Target Hardware</h2>
        <p className="text-sm text-slate-400">Select the STM32 board you are flashing.</p>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 gap-5">
        {boards.map((board) => {
          const isSelected = selectedBoardId === board.id;

          return (
            <div
              key={board.id}
              onClick={() => onSelectBoard(board.id)}
              className={`
                group relative p-5 rounded-2xl cursor-pointer bg-slate-800/60 backdrop-blur-sm border transition-all duration-200 ease-out
                hover:-translate-y-0.5 hover:shadow-[0_12px_30px_-10px_rgba(59,130,246,0.3)] hover:border-slate-500
                ${
                  isSelected
                    ? 'border-blue-500 shadow-[0_0_20px_rgba(59,130,246,0.25)] bg-slate-800'
                    : 'border-slate-700/80'
                }
              `}
            >
              {isSelected && (
                <div className="absolute top-4 right-4 w-3 h-3 bg-blue-500 rounded-full shadow-[0_0_8px_rgba(59,130,246,0.8)]" />
              )}

              <h3 className="text-lg font-semibold mb-1.5 text-slate-50 pr-6">{board.name}</h3>
              <p className="text-xs text-slate-400 mb-4">{board.notes}</p>

              <div className="flex flex-wrap gap-2 mt-auto">
                <span className="px-2.5 py-1 text-xs font-medium bg-slate-900 border border-slate-700 text-slate-300 rounded-lg">
                  {board.mcu}
                </span>
                <span className="px-2.5 py-1 text-xs font-medium bg-slate-900 border border-slate-700 text-slate-300 rounded-lg">
                  Up to {board.flashSizeKB} KB Flash
                </span>
                {board.supportedTransports.map((t) => (
                  <span
                    key={t}
                    className="px-2.5 py-1 text-xs font-medium bg-blue-500/10 border border-blue-500/30 text-blue-400 rounded-lg uppercase tracking-wider"
                  >
                    {t}
                  </span>
                ))}
              </div>
            </div>
          );
        })}
      </div>

      {selectedBoard && selectedBoard.supportedTransports.length > 1 && (
        <div className="mt-5 p-4 rounded-xl bg-slate-900/70 border border-slate-800 flex flex-wrap items-center justify-between gap-4">
          <div>
            <p className="text-sm font-medium text-slate-200">Connection Method</p>
            <p className="text-xs text-slate-400">
              Choose whether to flash {selectedBoard.mcu} over direct USB DFU or an ST-Link probe.
            </p>
          </div>
          <div className="flex gap-2">
            {selectedBoard.supportedTransports.map((transport) => {
              const active = selectedTransport === transport;
              return (
                <button
                  key={transport}
                  type="button"
                  onClick={() => onSelectTransport(transport)}
                  className={`px-3.5 py-2 text-xs font-semibold rounded-lg border transition-all ${
                    active
                      ? 'bg-blue-600 border-blue-500 text-white shadow-[0_0_12px_rgba(37,99,235,0.4)]'
                      : 'bg-slate-800 border-slate-700 text-slate-300 hover:border-slate-500'
                  }`}
                >
                  {TRANSPORT_LABELS[transport]}
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
};
