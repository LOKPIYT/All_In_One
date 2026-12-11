# GitHub Repository Setup Instructions

Follow these steps to get your All_In_One repository live on GitHub.

## Step 1: Create GitHub Repository

1. Go to [github.com](https://github.com) and log in
2. Click the **+** icon (top right) → **New repository**
3. Configure the repository:
   - **Repository name:** `All_In_One`
   - **Description:** "Fast Windows installer app that pulls installers from GitHub or Google Drive"
   - **Visibility:** Public (or Private if you prefer)
   - **DO NOT** initialize with README, .gitignore, or license (we already have these)
4. Click **Create repository**

## Step 2: Push Your Code

GitHub will show you commands. Use these instead (we've already set up the repo):

```bash
cd "c:\Users\Windows 25H2\OneDrive\Desktop\All_In_One"
git remote add origin https://github.com/LOKPIYT/All_In_One.git
git push -u origin main
```

**If you get authentication errors:**

Option A: Use Personal Access Token
1. Go to GitHub → Settings → Developer settings → Personal access tokens → Tokens (classic)
2. Generate new token (classic) with `repo` scope
3. Copy the token
4. When git asks for password, paste the token

Option B: Use GitHub CLI
```bash
gh auth login
# Follow the prompts
git push -u origin main
```

## Step 3: Verify Upload

Go to `https://github.com/LOKPIYT/All_In_One` and verify:
- ✓ All source files are visible
- ✓ README.md displays on the main page
- ✓ `installers/` folder structure exists
- ✓ `.github/workflows/build.yml` is present (Actions tab)

## Step 4: Create First Release

This triggers the automated build and creates a downloadable executable.

```bash
cd "c:\Users\Windows 25H2\OneDrive\Desktop\All_In_One"
git tag -a v1.0.0 -m "Initial release"
git push origin v1.0.0
```

**What happens:**
1. GitHub Actions detects the tag
2. Automatically builds `allinone.exe` on Windows runner
3. Creates a Release with the executable attached
4. Users can download it from the Releases page

**Monitor the build:**
- Go to your repo → **Actions** tab
- Watch the "Build Release" workflow
- It takes 5-10 minutes for the first build (Rust compilation)

## Step 5: Add Installers

### Small Files (under 100 MB)

1. Add files to the appropriate `installers/` folder:
   ```bash
   # Example: add Chrome installer
   copy "C:\path\to\ChromeSetup.exe" "installers\Browsers\"
   git add installers/Browsers/ChromeSetup.exe
   git commit -m "Add Chrome browser installer"
   git push
   ```

2. Create more categories as needed:
   ```bash
   mkdir installers/Development
   mkdir installers/Gaming
   # etc.
   ```

### Large Files (over 100 MB)

GitHub rejects files over 100 MB in commits. Use Releases instead:

1. Go to your repo → **Releases** → **Draft a new release**
2. Tag: `installers-v1` (or any tag)
3. Title: "Large Installers - Set 1" (or category name)
4. Drag and drop large files into the release
5. Click **Publish release**

The app reads these automatically. Each release becomes a category.

## Step 6: Configure Repository Settings (Optional)

### Enable Actions (if disabled)
- Go to **Settings** → **Actions** → **General**
- Under "Actions permissions", choose **Allow all actions**
- Save

### Set Repository Topics
- Go to your repo main page
- Click the gear icon next to "About"
- Add topics: `rust`, `windows`, `installer`, `egui`, `driver-installation`
- Save

### Add Repository Description
- Same "About" section
- Description: "Fast Windows installer app that pulls installers from GitHub or Google Drive"
- Website: (leave blank or add your site)
- Save

## Step 7: Test the App

1. Download `All_In_One.exe` from your Releases page
2. Run it (allow admin rights)
3. It should connect to your repo automatically
4. Verify it lists your installers correctly
5. Test downloading and installing an item

**Default configuration:**
- Repository: `LOKPIYT/All_In_One`
- Folder: `installers`
- Branch: `main`

Change these in the app's Settings panel if needed.

## Maintenance Tasks

### Update the App

1. Make changes to source code
2. Test locally: `cargo build --release`
3. Commit and push:
   ```bash
   git add .
   git commit -m "Description of changes"
   git push
   ```

### Create New Releases

```bash
# Increment version
git tag -a v1.1.0 -m "Version 1.1.0 - New features"
git push origin v1.1.0
```

GitHub Actions builds and attaches the new executable automatically.

### Add More Installers

**Via Git (small files):**
```bash
git add installers/
git commit -m "Add new installers"
git push
```

**Via Releases (large files):**
- Create a new release and attach files

### Update Documentation

```bash
git add README.md CONTRIBUTING.md
git commit -m "Update documentation"
git push
```

## Private Repository Setup

If you made the repo private:

1. Users need a Personal Access Token to access it
2. Create a token:
   - GitHub → Settings → Developer settings → Personal access tokens
   - Fine-grained token with **read-only Contents** permission
   - Copy the token

3. Each user enters the token in the app:
   - Open **Settings**
   - Paste token in "GitHub Token" field
   - Save

**Security notes:**
- The token is stored in `AllInOne.txt` next to the exe (plain text)
- Never commit or share this file
- Use read-only tokens with minimal scope
- Rotate tokens periodically

## Troubleshooting

**Push rejected - no access**
- Use HTTPS with Personal Access Token
- Or configure SSH keys

**Actions workflow not running**
- Check Actions are enabled in Settings
- Verify `.github/workflows/build.yml` is present
- Tags must follow format `v*` to trigger builds

**Executable not attached to release**
- Check Actions tab for build errors
- Workflow runs only on tags starting with `v`
- Manual trigger: Actions tab → Build Release → Run workflow

**Users can't download installers**
- Verify repo is public, or users have token
- Check installers are committed or attached to releases
- Verify file paths match folder structure

## Next Steps

1. ✅ Create GitHub repository
2. ✅ Push code to GitHub
3. ✅ Create first release (trigger build)
4. ✅ Add installers to repo
5. ✅ Test the app downloads and installs correctly
6. ✅ Share the repo with users

## Resources

- [GitHub Docs - Creating a repository](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository)
- [GitHub Docs - Personal access tokens](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/creating-a-personal-access-token)
- [GitHub Docs - Releases](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository)
- [Rust Installation](https://rustup.rs/)

---

**Ready to push?** Run these commands:

```bash
cd "c:\Users\Windows 25H2\OneDrive\Desktop\All_In_One"
git remote add origin https://github.com/LOKPIYT/All_In_One.git
git push -u origin main
git tag -a v1.0.0 -m "Initial release"
git push origin v1.0.0
```

Then visit `https://github.com/LOKPIYT/All_In_One/releases` in 10 minutes to download your build!
