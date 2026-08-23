import 'package:flutter/material.dart';

import 'features/home_screen.dart';
import 'services/mobile_auth.dart';
import 'state/warehouse_controller.dart';

class SmartBillingMobileApp extends StatefulWidget {
  const SmartBillingMobileApp({super.key});

  @override
  State<SmartBillingMobileApp> createState() => _SmartBillingMobileAppState();
}

class _SmartBillingMobileAppState extends State<SmartBillingMobileApp> {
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

        setState(() {
          _controller = controller;
        });
      },
      onError: (error) {
        if (!mounted) {
          return;
        }

        setState(() {
          _controllerError = error;
        });
      },
    );
  }

  @override
  void dispose() {
    _controller?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      title: 'Smart Billing Mobile',
      theme: ThemeData(
        colorSchemeSeed: const Color(0xFF0F766E),
        useMaterial3: true,
        scaffoldBackgroundColor: const Color(0xFFF3F7F6),
      ),
      home: _buildHome(),
    );
  }

  Widget _buildHome() {
    final controller = _controller;
    if (_controllerError != null) {
      return Scaffold(
        body: Center(
          child: Text('Failed to load warehouse data: $_controllerError'),
        ),
      );
    }

    if (controller == null) {
      return const Scaffold(
        body: Center(
          child: CircularProgressIndicator(),
        ),
      );
    }

    if (!_syncStarted) {
      _syncStarted = true;
      // Authenticate against the API before pushing events (JWT required).
      MobileAuth.login();
      // /sync/push is the offline-events ingest endpoint.
      controller.startSyncLoop(
        Uri.parse('${MobileAuth.apiBase}/sync/push'),
      );
    }

    return HomeScreen(controller: controller);
  }
}