import 'package:flutter/material.dart';

import '../models/payment_split.dart';

class SplitPaymentDialog extends StatefulWidget {
  const SplitPaymentDialog({
    super.key,
    required this.grandTotal,
  });

  final double grandTotal;

  @override
  State<SplitPaymentDialog> createState() => _SplitPaymentDialogState();
}

class _SplitPaymentDialogState extends State<SplitPaymentDialog> {
  final _cashController = TextEditingController();
  final _cardController = TextEditingController();
  final _upiController = TextEditingController();
  final _creditController = TextEditingController();
  final _nameController = TextEditingController();
  final _phoneController = TextEditingController();

  double _cash = 0;
  double _card = 0;
  double _upi = 0;
  double _credit = 0;

  @override
  void initState() {
    super.initState();
    // Default to Cash full payment for quick checkout
    _cash = widget.grandTotal;
    _cashController.text = _cash.toStringAsFixed(2);
  }

  double get _totalPaid => _cash + _card + _upi + _credit;
  double get _balanceRemaining => widget.grandTotal - _totalPaid;
  double get _changeDue => _totalPaid > widget.grandTotal ? _totalPaid - widget.grandTotal : 0.0;

  void _onConfirm() {
    if (_totalPaid < widget.grandTotal - 0.01) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            'Remaining balance: ₹${_balanceRemaining.toStringAsFixed(2)}. Please complete payment.',
          ),
          backgroundColor: Colors.red,
        ),
      );
      return;
    }

    final split = PaymentSplit(
      cash: _cash,
      card: _card,
      upi: _upi,
      credit: _credit,
    );

    Navigator.of(context).pop({
      'payment_split': split,
      'customer_name': _nameController.text.trim().isEmpty ? null : _nameController.text.trim(),
      'customer_phone': _phoneController.text.trim().isEmpty ? null : _phoneController.text.trim(),
    });
  }

  @override
  Widget build(BuildContext context) {
    return Dialog(
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      child: Container(
        width: 520,
        padding: const EdgeInsets.all(24),
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Text(
                    'Complete Payment',
                    style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                          fontWeight: FontWeight.bold,
                        ),
                  ),
                  IconButton(
                    icon: const Icon(Icons.close),
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                ],
              ),
              const Divider(height: 24),
              // Grand Total banner
              Container(
                padding: const EdgeInsets.all(16),
                decoration: BoxDecoration(
                  color: Theme.of(context).colorScheme.primaryContainer,
                  borderRadius: BorderRadius.circular(12),
                ),
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    const Text(
                      'Bill Amount Due:',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.w600),
                    ),
                    Text(
                      '₹${widget.grandTotal.toStringAsFixed(2)}',
                      style: TextStyle(
                        fontSize: 22,
                        fontWeight: FontWeight.bold,
                        color: Theme.of(context).colorScheme.onPrimaryContainer,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 16),

              // Customer details (optional)
              Text('Customer Details (Optional)', style: Theme.of(context).textTheme.titleSmall),
              const SizedBox(height: 8),
              Row(
                children: [
                  Expanded(
                    child: TextField(
                      controller: _nameController,
                      decoration: const InputDecoration(
                        labelText: 'Customer Name',
                        isDense: true,
                        border: OutlineInputBorder(),
                      ),
                    ),
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    child: TextField(
                      controller: _phoneController,
                      keyboardType: TextInputType.phone,
                      decoration: const InputDecoration(
                        labelText: 'Mobile Number',
                        isDense: true,
                        border: OutlineInputBorder(),
                      ),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 20),

              // Payment Split Inputs
              Text('Multi-Tender Payment Breakdown', style: Theme.of(context).textTheme.titleSmall),
              const SizedBox(height: 12),

              _buildTenderField(
                label: 'Cash (₹)',
                icon: Icons.payments_outlined,
                controller: _cashController,
                onChanged: (val) => setState(() => _cash = double.tryParse(val) ?? 0.0),
                quickPreset: () => setState(() {
                  _cash = widget.grandTotal;
                  _card = _upi = _credit = 0;
                  _cashController.text = _cash.toStringAsFixed(2);
                  _cardController.clear();
                  _upiController.clear();
                  _creditController.clear();
                }),
              ),
              const SizedBox(height: 10),

              _buildTenderField(
                label: 'Card / POS Terminal (₹)',
                icon: Icons.credit_card_outlined,
                controller: _cardController,
                onChanged: (val) => setState(() => _card = double.tryParse(val) ?? 0.0),
              ),
              const SizedBox(height: 10),

              _buildTenderField(
                label: 'UPI / QR Code (₹)',
                icon: Icons.qr_code_2_outlined,
                controller: _upiController,
                onChanged: (val) => setState(() => _upi = double.tryParse(val) ?? 0.0),
              ),
              const SizedBox(height: 10),

              _buildTenderField(
                label: 'Store Credit / Udhar (₹)',
                icon: Icons.account_balance_wallet_outlined,
                controller: _creditController,
                onChanged: (val) => setState(() => _credit = double.tryParse(val) ?? 0.0),
              ),

              const Divider(height: 28),

              // Payment Summary & Change calculation
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  const Text('Total Paid:'),
                  Text(
                    '₹${_totalPaid.toStringAsFixed(2)}',
                    style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 16),
                  ),
                ],
              ),
              const SizedBox(height: 6),
              if (_balanceRemaining > 0.009)
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    const Text('Balance Due:', style: TextStyle(color: Colors.red)),
                    Text(
                      '₹${_balanceRemaining.toStringAsFixed(2)}',
                      style: const TextStyle(fontWeight: FontWeight.bold, color: Colors.red),
                    ),
                  ],
                )
              else
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    const Text('Change to Return:', style: TextStyle(color: Colors.green)),
                    Text(
                      '₹${_changeDue.toStringAsFixed(2)}',
                      style: const TextStyle(
                        fontWeight: FontWeight.bold,
                        color: Colors.green,
                        fontSize: 16,
                      ),
                    ),
                  ],
                ),
              const SizedBox(height: 24),

              SizedBox(
                width: double.infinity,
                height: 48,
                child: FilledButton.icon(
                  onPressed: _onConfirm,
                  icon: const Icon(Icons.check_circle_outline),
                  label: const Text('Confirm Payment & Issue Invoice'),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildTenderField({
    required String label,
    required IconData icon,
    required TextEditingController controller,
    required ValueChanged<String> onChanged,
    VoidCallback? quickPreset,
  }) {
    return Row(
      children: [
        Expanded(
          child: TextField(
            controller: controller,
            keyboardType: const TextInputType.numberWithOptions(decimal: true),
            onChanged: onChanged,
            decoration: InputDecoration(
              labelText: label,
              prefixIcon: Icon(icon),
              isDense: true,
              border: const OutlineInputBorder(),
            ),
          ),
        ),
        if (quickPreset != null) ...[
          const SizedBox(width: 8),
          OutlinedButton(
            onPressed: quickPreset,
            style: OutlinedButton.styleFrom(padding: const EdgeInsets.symmetric(horizontal: 12)),
            child: const Text('Full'),
          ),
        ],
      ],
    );
  }
}
