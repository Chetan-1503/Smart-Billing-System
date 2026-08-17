using System.Windows.Controls;
using System.Windows.Input;
using SMart.POS.ViewModels;

namespace SMart.POS.Views;

public partial class BillingView : UserControl
{
    private BillingViewModel? _vm;

    public BillingView()
    {
        InitializeComponent();
        DataContextChanged += (_, _) => _vm = DataContext as BillingViewModel;
    }

    public void FocusSearch() => SearchBox.Focus();

    private void SearchBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            _ = _vm?.AddItemAsync();
        }
    }
}