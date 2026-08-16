import 'package:flutter/material.dart';

import 'billing_screen.dart';
import 'data/billing_repository.dart';
import 'sync/sync_worker.dart';

class SmartBillingPosApp extends StatefulWidget {
  const SmartBillingPosApp({super.key, required this.repository, required this.syncWorker});

  final BillingRepository repository;
  final SyncWorker syncWorker;

  @override
  State<SmartBillingPosApp> createState() => _SmartBillingPosAppState();
}

class _SmartBillingPosAppState extends State<SmartBillingPosApp> {
  @override
  void dispose() {
    widget.syncWorker.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      title: 'Smart Billing POS',
      theme: ThemeData(
        colorSchemeSeed: const Color(0xFF1F4E5F),
        useMaterial3: true,
        scaffoldBackgroundColor: const Color(0xFFF7F4EF),
      ),
      home: BillingScreen(repository: widget.repository),
    );
  }
}