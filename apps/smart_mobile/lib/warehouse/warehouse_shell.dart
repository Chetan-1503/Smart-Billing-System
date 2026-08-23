import 'package:flutter/material.dart';

import '../core/api_client.dart';
import 'features/home_screen.dart';
import 'services/mobile_auth.dart';
import 'state/warehouse_controller.dart';

/// Hosts the warehouse toolset (stock audit, expiry tracker, barcode scan)
/// inside the main app shell. Bootstraps the local store and the
/// offline-event sync loop against the Rust API.
class WarehouseShell extends StatefulWidget {
  const WarehouseShell({super.key});

  @override
  State<WarehouseShell> createState() => _WarehouseShellState();
}

class _WarehouseShellState extends State<WarehouseShell> {
  WarehouseController? _controller;
  Object? _controllerError;
  bool _syncStarted = false;

  @override
  void initState() {
    super.initState();
    WarehouseController.load().then(
      (controller) {
        if (!mounted) {
          controller.dispose();
          return;
        }
        setState(() => _controller = controller);
      },
      onError: (error) {
        if (!mounted) return;
        setState(() => _controllerError = error);
      },
    );
  }

  @override
  void dispose() {
    _controller?.dispose();
    super.dispose();
  }

  void _startSync(WarehouseController controller) {
    if (_syncStarted) return;
    _syncStarted = true;
    // JWT is required by /sync/push; reuse the same credentials flow.
    MobileAuth.login().then((_) {
      if (!mounted) return;
      controller.startSyncLoop(
        Uri.parse('${ApiClient.baseUrl}/sync/push'),
      );
    });
  }

  @override
  Widget build(BuildContext context) {
    final controller = _controller;
    if (_controllerError != null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Text('Failed to load warehouse data: $_controllerError',
              textAlign: TextAlign.center),
        ),
      );
    }
    if (controller == null) {
      return const Center(child: CircularProgressIndicator());
    }
    _startSync(controller);
    return HomeScreen(controller: controller);
  }
}
