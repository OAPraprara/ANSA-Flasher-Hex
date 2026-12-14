import React, { useState, useEffect, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { DeviceStatusBar } from './components/DeviceStatusBar';
import { BoardPicker } from './components/BoardPicker';
import { HexFilePicker } from './components/HexFilePicker';
import { FlashingProgress } from './components/FlashingProgress';
import { ConfirmationModal } from './components/ConfirmationModal';
import { SuccessScreen } from './components/SuccessScreen';
import { SUPPORTED_BOARDS } from './data/boards';
import { DeviceConnectionState, FlashTransport, HexFileInfo } from './types';

export const App: React.FC = () => {
  const [selectedBoardId, setSelectedBoardId] = useState<string | null>(SUPPORTED_BOARDS[0].id);
  const [selectedTransport, setSelectedTransport] = useState<FlashTransport>(SUPPORTED_BOARDS[0].defaultTransport);
  const [selectedHexPath, setSelectedHexPath] = useState<string | null>(null);
  const [hexInfo, setHexInfo] = useState<HexFileInfo | null>(null);
  const [hexError, setHexError] = useState<string | null>(null);
  const [isInspecting, setIsInspecting] = useState(false);

  const [isFlashing, setIsFlashing] = useState(false);
  const [flashError, setFlashError] = useState<string | null>(null);
  const [progressResetKey, setProgressResetKey] = useState(0);
  const [showConfirm, setShowConfirm] = useState(false);
  const [showSuccess, setShowSuccess] = useState(false);

  const [deviceConnection, setDeviceConnection] = useState<DeviceConnectionState>({
    stlinkConnected: false,
    dfuConnected: false,
  });

  const selectedBoard = SUPPORTED_BOARDS.find((b) => b.id === selectedBoardId);

  const handleSelectBoard = useCallback((boardId: string) => {
    setSelectedBoardId(boardId);
    setFlashError(null);
    const board = SUPPORTED_BOARDS.find((b) => b.id === boardId);
    if (board) {
      setSelectedTransport(board.defaultTransport);
    }
  }, []);

  const inspectHex = useCallback(async (filePath: string, mcuId: string) => {
    setIsInspecting(true);
    setHexError(null);
    setFlashError(null);
    try {
      const info = await invoke<HexFileInfo>('inspect_hex_file', {
        filePath,
        mcuId,
      });
      setHexInfo(info);
    } catch (err) {
      setHexInfo(null);
      setHexError(String(err));
    } finally {
      setIsInspecting(false);
    }
  }, []);

  // Re-validate selected .hex file if user switches to a different MCU
  useEffect(() => {
    if (selectedHexPath && selectedBoard) {
      inspectHex(selectedHexPath, selectedBoard.mcuId);
    }
  }, [selectedBoard, selectedHexPath, inspectHex]);

  const handleFileSelected = useCallback(
    (filePath: string) => {
      setSelectedHexPath(filePath);
      if (selectedBoard) {
        inspectHex(filePath, selectedBoard.mcuId);
      }
    },
    [selectedBoard, inspectHex]
  );

  const handleClearFile = useCallback(() => {
    setSelectedHexPath(null);
    setHexInfo(null);
    setHexError(null);
    setFlashError(null);
  }, []);

  const handleFlashConfirm = async () => {
    setShowConfirm(false);
    if (!selectedBoard || !hexInfo) return;

    setFlashError(null);
    setProgressResetKey((k) => k + 1);
    setIsFlashing(true);

    try {
      if (selectedTransport === 'dfu') {
        await invoke('flash_firmware_dfu', {
          firmwarePath: hexInfo.path,
          mcuId: selectedBoard.mcuId,
        });
      } else {
        await invoke('flash_firmware_stlink', {
          firmwarePath: hexInfo.path,
          mcuId: selectedBoard.mcuId,
        });
      }
      setShowSuccess(true);
    } catch (err) {
      console.error('Flashing failed:', err);
      setFlashError(String(err));
    } finally {
      setIsFlashing(false);
    }
  };

  const handleFlashAgain = () => {
    setShowSuccess(false);
    setShowConfirm(true);
  };

  const resetFlow = () => {
    setShowSuccess(false);
    setFlashError(null);
    handleClearFile();
  };

  const targetHardwareReady =
    selectedTransport === 'dfu' ? deviceConnection.dfuConnected : deviceConnection.stlinkConnected;

  const canFlash = Boolean(selectedBoard && hexInfo && !hexError && !isInspecting && !isFlashing);

  if (showSuccess && selectedBoard && hexInfo) {
    return (
      <SuccessScreen
        boardName={selectedBoard.name}
        fileName={hexInfo.name}
        imageSizeBytes={hexInfo.imageSizeBytes}
        startAddress={hexInfo.startAddress}
        transport={selectedTransport}
        onFlashAgain={handleFlashAgain}
        onReset={resetFlow}
      />
    );
  }

  return (
    <div className="min-h-screen bg-slate-950 p-8 pb-28 font-sans flex flex-col gap-8">
      <header className="text-center">
        <h1 className="text-4xl font-bold text-white mb-2 tracking-tight">ANSA Flasher</h1>
        <p className="text-slate-400">Local STM32 .hex Firmware Flasher</p>
      </header>

      <main className="max-w-5xl mx-auto w-full space-y-10">
        <section>
          <BoardPicker
            boards={SUPPORTED_BOARDS}
            selectedBoardId={selectedBoardId}
            selectedTransport={selectedTransport}
            onSelectBoard={handleSelectBoard}
            onSelectTransport={setSelectedTransport}
          />
        </section>

        <section>
          <HexFilePicker
            disabled={!selectedBoard}
            hexInfo={hexInfo}
            hexError={hexError}
            isInspecting={isInspecting}
            onFileSelected={handleFileSelected}
            onClearFile={handleClearFile}
          />
        </section>

        {selectedBoard && !targetHardwareReady && (
          <div className="p-4 rounded-xl bg-amber-950/40 border border-amber-500/30 text-amber-200 text-sm text-center">
            {selectedTransport === 'dfu'
              ? 'No STM32 DFU bootloader detected yet. Hold BOOT0 (or BOOT button), press Reset, and connect via USB.'
              : 'No ST-Link (SWD) probe detected yet. Connect your Nucleo or ST-Link adapter via USB.'}
          </div>
        )}

        {flashError && (
          <div className="p-4 rounded-xl bg-red-950/50 border border-red-500/40 text-red-200 text-sm">
            <strong className="block text-red-400 mb-1">Flashing Error</strong>
            <span className="font-mono text-xs break-all">{flashError}</span>
          </div>
        )}

        <section className="flex justify-center pt-2">
          <button
            type="button"
            onClick={() => setShowConfirm(true)}
            disabled={!canFlash}
            className={`px-10 py-4 font-bold rounded-xl shadow-[0_0_20px_rgba(37,99,235,0.4)] transition-all text-lg tracking-wide focus:outline-none focus:ring-2 focus:ring-blue-500/50 ${
              !canFlash
                ? 'bg-slate-700 text-slate-400 cursor-not-allowed shadow-none'
                : 'bg-blue-600 hover:bg-blue-500 text-white hover:shadow-[0_0_30px_rgba(37,99,235,0.6)] active:scale-95'
            }`}
          >
            {isFlashing ? 'FLASHING...' : 'FLASH DEVICE'}
          </button>
        </section>
      </main>

      <DeviceStatusBar onStatusChange={setDeviceConnection} />
      <FlashingProgress resetKey={progressResetKey} />
      <ConfirmationModal
        isOpen={showConfirm}
        onClose={() => setShowConfirm(false)}
        onConfirm={handleFlashConfirm}
        board={selectedBoard}
        hexFile={hexInfo}
        transport={selectedTransport}
      />
    </div>
  );
};
