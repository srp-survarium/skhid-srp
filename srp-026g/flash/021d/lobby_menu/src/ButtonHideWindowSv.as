package
{
   import survarium.buttons.ButtonClick;

   public dynamic class ButtonHideWindowSv extends ButtonClick
   {
      public function ButtonHideWindowSv()
      {
         super();
         preventAutosizing = true;
         addFrameScript(9,stop,19,stop,29,stop,39,stop);
      }
   }
}
