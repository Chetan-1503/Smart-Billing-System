import 'package:flutter/material.dart';

import '../state/warehouse_controller.dart';

class ExpiryTrackerScreen extends StatelessWidget {
  const ExpiryTrackerScreen({super.key, required this.controller});

  final WarehouseController controller;

  @override
  Widget build(BuildContext context) {
    final inventory = controller.inventory;

    return Scaffold(
      appBar: AppBar(
        title: const Text('Batch Expiry Inspector'),
      ),
      body: ListView.builder(
        padding: const EdgeInsets.all(16),
        itemCount: inventory.length,
        itemBuilder: (context, index) {
          final item = inventory[index];
          return Card(
            elevation: 0,
            margin: const EdgeInsets.only(bottom: 12),
            child: ListTile(
              leading: const CircleAvatar(
                backgroundColor: Colors.redAccent,
                child: Icon(Icons.event_busy, color: Colors.white, size: 20),
              ),
              title: Text(item.name, style: const TextStyle(fontWeight: FontWeight.bold)),
              subtitle: Text(
                'SKU: ${item.sku} | Batch: ${item.batchNo}\nExpiry Date: ${item.expiryLabel} | Location: ${item.shelfLocation}',
              ),
              trailing: Chip(
                avatar: const Icon(Icons.inventory_2_outlined, size: 16),
                label: Text('${item.onHand} units'),
              ),
            ),
          );
        },
      ),
    );
  }
}
