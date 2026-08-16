import 'package:flutter/material.dart';
import 'package:sqflite_common_ffi/sqflite_ffi.dart';

import 'src/app.dart';
import 'src/data/billing_repository.dart';
import 'src/data/local_database.dart';
import 'src/sync/sync_worker.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  sqfliteFfiInit();
  databaseFactory = databaseFactoryFfi;

  final database = await LocalDatabase.open();
  final repository = BillingRepository(database, deviceId: 'counter-01');
  await repository.seedDemoCatalog();
  final syncWorker = SyncWorker(
    repository: repository,
    endpointUri: Uri.parse('http://127.0.0.1:8000/sync/events'),
  );
  await syncWorker.start();

  runApp(SmartBillingPosApp(repository: repository, syncWorker: syncWorker));
}
