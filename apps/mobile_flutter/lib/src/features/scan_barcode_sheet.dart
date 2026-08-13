import 'package:flutter/material.dart';
import 'package:mobile_scanner/mobile_scanner.dart';
import 'package:permission_handler/permission_handler.dart';

class ScanBarcodeSheet extends StatefulWidget {
  const ScanBarcodeSheet({super.key});

  @override
  State<ScanBarcodeSheet> createState() => _ScanBarcodeSheetState();
}

class _ScanBarcodeSheetState extends State<ScanBarcodeSheet> {
  final MobileScannerController _scannerController = MobileScannerController();
  final TextEditingController _manualBarcodeController = TextEditingController();
  bool _hasScanned = false;
  String? _scannerNote;
  bool _cameraReady = false;
  bool _requestingPermission = true;
  bool _torchEnabled = false;

  @override
  void initState() {
    super.initState();
    _requestCameraPermission();
  }

  @override
  void dispose() {
    _scannerController.dispose();
    _manualBarcodeController.dispose();
    super.dispose();
  }

  Future<void> _requestCameraPermission() async {
    final status = await Permission.camera.status;
    if (!mounted) return;

    if (status.isGranted) {
      setState(() {
        _cameraReady = true;
        _requestingPermission = false;
      });
      return;
    }

    final result = await Permission.camera.request();
    if (!mounted) return;

    setState(() {
      _cameraReady = result.isGranted;
      _requestingPermission = false;
      _scannerNote = result.isGranted
          ? null
          : 'Camera access is required for live scanning. You can still use manual entry below.';
    });
  }

  Future<void> _openAppSettings() async {
    await openAppSettings();
  }

  void _handleCapture(BarcodeCapture capture) {
    if (_hasScanned) return;

    final barcodes = capture.barcodes;
    if (barcodes.isEmpty) return;

    final code = barcodes.first.rawValue;
    if (code == null || code.isEmpty) return;

    _hasScanned = true;
    Navigator.of(context).pop(code);
  }

  void _submitManualBarcode() {
    final code = _manualBarcodeController.text.trim();
    if (code.isEmpty) {
      setState(() {
        _scannerNote = 'Enter a barcode or SKU to continue.';
      });
      return;
    }

    _hasScanned = true;
    Navigator.of(context).pop(code);
  }

  @override
  Widget build(BuildContext context) {
    final bottomPadding = MediaQuery.of(context).viewInsets.bottom;

    return SafeArea(
      child: Padding(
        padding: EdgeInsets.only(bottom: bottomPadding),
        child: SizedBox(
          height: MediaQuery.of(context).size.height * 0.75,
          child: Column(
            children: [
              Padding(
                padding: const EdgeInsets.all(16),
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Text('Scan Barcode', style: Theme.of(context).textTheme.titleLarge),
                    Row(
                      children: [
                        if (_cameraReady)
                          IconButton(
                            icon: Icon(
                              _torchEnabled ? Icons.flash_on : Icons.flash_off,
                              color: _torchEnabled ? Colors.amber : null,
                            ),
                            onPressed: () {
                              _scannerController.toggleTorch();
                              setState(() => _torchEnabled = !_torchEnabled);
                            },
                          ),
                        IconButton(
                          onPressed: () => Navigator.of(context).pop(),
                          icon: const Icon(Icons.close),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  child: ClipRRect(
                    borderRadius: BorderRadius.circular(16),
                    child: Container(
                      color: Colors.black,
                      child: _requestingPermission
                          ? const Center(child: CircularProgressIndicator())
                          : _cameraReady
                              ? MobileScanner(
                                  controller: _scannerController,
                                  onDetect: _handleCapture,
                                )
                              : Center(
                                  child: Padding(
                                    padding: const EdgeInsets.all(24),
                                    child: Column(
                                      mainAxisSize: MainAxisSize.min,
                                      children: [
                                        const Icon(Icons.videocam_off_outlined,
                                            color: Colors.white70, size: 56),
                                        const SizedBox(height: 12),
                                        Text(
                                          'Camera permission not granted.',
                                          style: Theme.of(context)
                                              .textTheme
                                              .titleMedium
                                              ?.copyWith(color: Colors.white),
                                          textAlign: TextAlign.center,
                                        ),
                                        const SizedBox(height: 16),
                                        FilledButton.tonalIcon(
                                          onPressed: _openAppSettings,
                                          icon: const Icon(Icons.settings),
                                          label: const Text('Open Settings'),
                                        ),
                                      ],
                                    ),
                                  ),
                                ),
                    ),
                  ),
                ),
              ),
              Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (_scannerNote != null) ...[
                      Text(
                        _scannerNote!,
                        style: TextStyle(color: Theme.of(context).colorScheme.error),
                      ),
                      const SizedBox(height: 8),
                    ],
                    TextField(
                      controller: _manualBarcodeController,
                      decoration: const InputDecoration(
                        labelText: 'Manual barcode or SKU',
                        border: OutlineInputBorder(),
                        isDense: true,
                      ),
                      onSubmitted: (_) => _submitManualBarcode(),
                    ),
                    const SizedBox(height: 8),
                    FilledButton.icon(
                      onPressed: _submitManualBarcode,
                      icon: const Icon(Icons.keyboard_outlined),
                      label: const Text('Use Manual Entry'),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}