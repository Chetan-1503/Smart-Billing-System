import 'package:flutter/material.dart';

import 'core/api_client.dart';
import 'core/auth_scope.dart';
import 'core/auth_state.dart';
import 'screens/home_shell.dart';
import 'screens/login_screen.dart';
import 'theme.dart';

void main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final api = ApiClient();
  final auth = AuthState(api);
  await auth.restore();
  debugPrint('SmartMobile base URL: ${ApiClient.baseUrl}');
  runApp(SmartMobileApp(auth: auth));
}

class SmartMobileApp extends StatelessWidget {
  final AuthState auth;

  const SmartMobileApp({super.key, required this.auth});

  @override
  Widget build(BuildContext context) {
    return AuthScope(
      notifier: auth,
      child: ListenableBuilder(
        listenable: auth,
        builder: (context, _) {
          return MaterialApp(
            title: 'S-Mart Mobile',
            debugShowCheckedModeBanner: false,
            theme: buildTheme(),
            home: auth.isLoggedIn ? const HomeShell() : const LoginScreen(),
          );
        },
      ),
    );
  }
}