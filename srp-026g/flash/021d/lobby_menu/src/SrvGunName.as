package
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import survarium.data.LocalizationData;
   
   public dynamic class SrvGunName extends MovieClip
   {
      
      public var textField_storage:TextField;
      
      public var textField_backpack:TextField;
      
      public var textField_auto:TextField;
      
      public function SrvGunName()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      internal function frame1() : *
      {
         LocalizationData.addTextField(this.textField_backpack,"backpack");
         LocalizationData.addTextField(this.textField_storage,"storage");
         LocalizationData.addTextField(this.textField_auto,"cost");
      }
   }
}

