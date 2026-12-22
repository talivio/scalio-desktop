;Language: Turkish (1055)
;The NSIS texts of the pages this installer shows, addressing the user with "sen".
;A string that is missing here falls back to English (MUI_LANGUAGEEX).

!insertmacro LANGFILE "Turkish" = "Türkçe" "Turkce"

!ifdef MUI_WELCOMEPAGE
  ${LangFileString} MUI_TEXT_WELCOME_INFO_TITLE "$(^NameDA) kurulumuna hoş geldin"
  ${LangFileString} MUI_TEXT_WELCOME_INFO_TEXT "Bu sihirbaz $(^NameDA) kurulumunda sana yol gösterir.$\r$\n$\r$\n$_CLICK"
!endif

!ifdef MUI_DIRECTORYPAGE
  ${LangFileString} MUI_TEXT_DIRECTORY_TITLE "Kurulum yeri"
  ${LangFileString} MUI_TEXT_DIRECTORY_SUBTITLE "$(^NameDA) uygulamasının kurulacağı klasörü seç."
!endif

!ifdef MUI_INSTFILESPAGE
  ${LangFileString} MUI_TEXT_INSTALLING_TITLE "Kuruluyor"
  ${LangFileString} MUI_TEXT_INSTALLING_SUBTITLE "$(^NameDA) kuruluyor, lütfen bekle."
  ${LangFileString} MUI_TEXT_FINISH_TITLE "Kurulum tamamlandı"
  ${LangFileString} MUI_TEXT_FINISH_SUBTITLE "Kurulum başarıyla tamamlandı."
  ${LangFileString} MUI_TEXT_ABORT_TITLE "Kurulum durduruldu"
  ${LangFileString} MUI_TEXT_ABORT_SUBTITLE "Kurulum tamamlanmadı."
!endif

!ifdef MUI_UNINSTFILESPAGE
  ${LangFileString} MUI_UNTEXT_UNINSTALLING_TITLE "Kaldırılıyor"
  ${LangFileString} MUI_UNTEXT_UNINSTALLING_SUBTITLE "$(^NameDA) kaldırılıyor, lütfen bekle."
  ${LangFileString} MUI_UNTEXT_FINISH_TITLE "Kaldırma tamamlandı"
  ${LangFileString} MUI_UNTEXT_FINISH_SUBTITLE "Kaldırma başarıyla tamamlandı."
  ${LangFileString} MUI_UNTEXT_ABORT_TITLE "Kaldırma durduruldu"
  ${LangFileString} MUI_UNTEXT_ABORT_SUBTITLE "Kaldırma tamamlanmadı."
!endif

!ifdef MUI_FINISHPAGE
  ${LangFileString} MUI_TEXT_FINISH_INFO_TITLE "$(^NameDA) kurulumu tamamlandı"
  ${LangFileString} MUI_TEXT_FINISH_INFO_TEXT "$(^NameDA) bilgisayarına kuruldu.$\r$\n$\r$\nKurulumu kapatmak için Bitir düğmesine bas."
  ${LangFileString} MUI_TEXT_FINISH_INFO_REBOOT "$(^NameDA) kurulumunun tamamlanması için bilgisayarının yeniden başlatılması gerekiyor. Şimdi yeniden başlatmak ister misin?"
!endif

!ifdef MUI_FINISHPAGE | MUI_UNFINISHPAGE
  ${LangFileString} MUI_TEXT_FINISH_REBOOTNOW "Şimdi yeniden başlat"
  ${LangFileString} MUI_TEXT_FINISH_REBOOTLATER "Daha sonra kendim yeniden başlatacağım"
  ${LangFileString} MUI_TEXT_FINISH_RUN "$(^NameDA) uygulamasını &başlat"
  ${LangFileString} MUI_TEXT_FINISH_SHOWREADME "Beni Oku dosyasını &göster"
  ${LangFileString} MUI_BUTTONTEXT_FINISH "&Bitir"
!endif

!ifdef MUI_UNCONFIRMPAGE
  ${LangFileString} MUI_UNTEXT_CONFIRM_TITLE "$(^NameDA) uygulamasını kaldır"
  ${LangFileString} MUI_UNTEXT_CONFIRM_SUBTITLE "$(^NameDA) bilgisayarından kaldırılacak."
!endif

!ifdef MUI_ABORTWARNING
  ${LangFileString} MUI_TEXT_ABORTWARNING "$(^Name) kurulumundan çıkmak istediğinden emin misin?"
!endif
