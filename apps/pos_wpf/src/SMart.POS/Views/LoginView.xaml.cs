using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using SMart.POS.Theming;
using SMart.POS.ViewModels;

namespace SMart.POS.Views;

public partial class LoginView : UserControl
{
    public LoginView()
    {
        InitializeComponent();
        Loaded += (_, _) =>
        {
            UpdateThemeToggle();
            UsernameBox.Focus();
        };
    }

    private void SignIn_Click(object sender, RoutedEventArgs e)
    {
        if (DataContext is LoginViewModel vm)
        {
            vm.Password = PasswordBox.Password;
            vm.LoginCommand.Execute(null);
        }
    }

    private void PasswordBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            e.Handled = true;
            SignIn_Click(sender, e);
        }
    }

    private void ThemeToggle_Click(object sender, RoutedEventArgs e)
    {
        ThemeService.ToggleMode();
        UpdateThemeToggle();
    }

    private void UpdateThemeToggle()
    {
        ThemeToggle.Content = ThemeService.Mode == UiThemeMode.Dark ? "☀" : "🌙";
    }
}
