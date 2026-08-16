class PaymentSplit {
  const PaymentSplit({
    this.cash = 0.0,
    this.card = 0.0,
    this.upi = 0.0,
    this.credit = 0.0,
  });

  final double cash;
  final double card;
  final double upi;
  final double credit;

  double get totalPaid => cash + card + upi + credit;

  Map<String, dynamic> toJson() {
    return {
      'cash': cash,
      'card': card,
      'upi': upi,
      'credit': credit,
      'total_paid': totalPaid,
    };
  }
}
