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
            vm.Password = RevealToggle.IsChecked == true
                ? PasswordReveal.Text
                : PasswordBox.Password;
            vm.LoginCommand.Execute(null);
        }
    }

<<<<<<< HEAD
=======
    private void RevealToggle_Click(object sender, RoutedEventArgs e)
    {
        var revealing = RevealToggle.IsChecked == true;
        if (revealing)
        {
            PasswordReveal.Text = PasswordBox.Password;
            PasswordBox.Visibility = Visibility.Collapsed;
            PasswordReveal.Visibility = Visibility.Visible;
            PasswordReveal.Focus();
            PasswordReveal.CaretIndex = PasswordReveal.Text.Length;
        }
        else
        {
            PasswordBox.Password = PasswordReveal.Text;
            PasswordReveal.Visibility = Visibility.Collapsed;
            PasswordBox.Visibility = Visibility.Visible;
            PasswordBox.Focus();
        }
    }

    private void PasswordReveal_TextChanged(object sender, TextChangedEventArgs e)
    {
        // Keep the secure box in sync while the reveal field is visible.
        if (RevealToggle.IsChecked == true)
        {
            PasswordBox.Password = PasswordReveal.Text;
        }
    }

>>>>>>> version-2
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
